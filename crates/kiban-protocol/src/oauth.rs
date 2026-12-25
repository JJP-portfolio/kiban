use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use kiban_types::ServerKind;
use reqwest::Client;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use crate::client::ProtocolError;

pub const DEFAULT_CLIENT_ID: &str = "kiban-desktop-rust";
pub const DEFAULT_SCOPES: &str = "board:play challenge:read challenge:write puzzle:read";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PkcePair {
    pub verifier: String,
    pub challenge: String,
    pub state: String,
}

/// Generates a cryptographically random PKCE verifier, S256 challenge, and CSRF state.
pub fn generate_pkce_pair() -> Result<PkcePair, ProtocolError> {
    let mut verifier_bytes = [0u8; 48];
    getrandom::fill(&mut verifier_bytes)
        .map_err(|e| ProtocolError::OAuth(format!("random failure: {e}")))?;
    let mut state_bytes = [0u8; 24];
    getrandom::fill(&mut state_bytes)
        .map_err(|e| ProtocolError::OAuth(format!("random failure: {e}")))?;

    let verifier = URL_SAFE_NO_PAD.encode(verifier_bytes);
    let challenge = compute_s256_challenge(&verifier);
    let state = URL_SAFE_NO_PAD.encode(state_bytes);
    Ok(PkcePair {
        verifier,
        challenge,
        state,
    })
}

pub fn compute_s256_challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(digest)
}

pub fn build_authorize_url(
    server: ServerKind,
    redirect_uri: &str,
    pkce: &PkcePair,
    client_id: &str,
) -> String {
    let base = server.base_url();
    let enc_redirect = percent_encode(redirect_uri);
    let enc_scopes = percent_encode(DEFAULT_SCOPES);
    format!(
        "{base}/oauth?response_type=code&client_id={client_id}&redirect_uri={enc_redirect}&scope={enc_scopes}&code_challenge_method=S256&code_challenge={}&state={}",
        pkce.challenge, pkce.state
    )
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: String,
}

/// Runs an end-to-end OAuth2 PKCE S256 loopback login flow on `127.0.0.1:0`.
pub async fn run_pkce_oauth_flow(
    server: ServerKind,
    http: &Client,
    open_browser: bool,
) -> Result<String, ProtocolError> {
    let pkce = generate_pkce_pair()?;
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| ProtocolError::OAuth(format!("loopback bind failed: {e}")))?;
    let port = listener
        .local_addr()
        .map_err(|e| ProtocolError::OAuth(format!("local_addr failed: {e}")))?
        .port();
    let redirect_uri = format!("http://127.0.0.1:{port}/callback");
    let auth_url = build_authorize_url(server, &redirect_uri, &pkce, DEFAULT_CLIENT_ID);

    if open_browser {
        let _ = open::that(&auth_url);
    }

    let (mut stream, _) =
        tokio::time::timeout(std::time::Duration::from_secs(180), listener.accept())
            .await
            .map_err(|_| ProtocolError::OAuth("OAuth2 login timed out after 180s".into()))?
            .map_err(|e| ProtocolError::OAuth(format!("accept failed: {e}")))?;

    let mut buf = [0u8; 4096];
    let n = stream
        .read(&mut buf)
        .await
        .map_err(|e| ProtocolError::OAuth(format!("read callback failed: {e}")))?;
    let req_text = String::from_utf8_lossy(&buf[..n]);
    let (code, state) = parse_callback_query(&req_text)?;

    if state != pkce.state {
        let body = "<html><body><h2>Error de estado OAuth2 en Kiban</h2></body></html>";
        let resp = format!(
            "HTTP/1.1 400 Bad Request\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = stream.write_all(resp.as_bytes()).await;
        return Err(ProtocolError::OAuth(
            "state mismatch in OAuth callback".into(),
        ));
    }

    let body = "<html><body style='font-family:sans-serif;background:#1e293b;color:#f8fafc;padding:2rem;'><h2>Kiban (棋盤) conectado correctamente</h2><p>Ya podés cerrar esta pestaña y volver a la ventana nativa.</p></body></html>";
    let resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(resp.as_bytes()).await;

    let token_url = format!("{}/api/token", server.base_url());
    let params = [
        ("grant_type", "authorization_code"),
        ("code", code.as_str()),
        ("code_verifier", pkce.verifier.as_str()),
        ("redirect_uri", redirect_uri.as_str()),
        ("client_id", DEFAULT_CLIENT_ID),
    ];
    let token_resp = http
        .post(&token_url)
        .form(&params)
        .send()
        .await
        .map_err(|e| ProtocolError::Http(e.to_string()))?;

    if !token_resp.status().is_success() {
        let status = token_resp.status();
        let txt = token_resp.text().await.unwrap_or_default();
        return Err(ProtocolError::OAuth(format!(
            "token exchange failed ({status}): {txt}"
        )));
    }

    let parsed: TokenResponse = token_resp
        .json()
        .await
        .map_err(|e| ProtocolError::Parse(format!("invalid token response: {e}")))?;
    Ok(parsed.access_token)
}

fn parse_callback_query(http_req: &str) -> Result<(String, String), ProtocolError> {
    let first_line = http_req.lines().next().unwrap_or_default();
    let path_and_query = first_line
        .split_whitespace()
        .nth(1)
        .ok_or_else(|| ProtocolError::OAuth("malformed HTTP callback".into()))?;
    let query = path_and_query
        .split('?')
        .nth(1)
        .ok_or_else(|| ProtocolError::OAuth("missing query string in callback".into()))?;

    let mut code = None;
    let mut state = None;
    for pair in query.split('&') {
        let mut kv = pair.splitn(2, '=');
        let k = kv.next().unwrap_or_default();
        let v = kv.next().unwrap_or_default();
        match k {
            "code" => code = Some(v.to_owned()),
            "state" => state = Some(v.to_owned()),
            "error" => return Err(ProtocolError::OAuth(format!("server returned error: {v}"))),
            _ => {}
        }
    }
    match (code, state) {
        (Some(c), Some(s)) => Ok((c, s)),
        _ => Err(ProtocolError::OAuth(
            "missing code or state in callback".into(),
        )),
    }
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 16);
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_s256_matches_rfc7636_vector() {
        // RFC 7636 Appendix B test vector
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let expected = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
        assert_eq!(compute_s256_challenge(verifier), expected);
    }

    #[test]
    fn callback_query_parses_code_and_state() {
        let req = "GET /callback?code=abc123&state=xyz789 HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n";
        let (c, s) = parse_callback_query(req).unwrap();
        assert_eq!(c, "abc123");
        assert_eq!(s, "xyz789");
    }
}
