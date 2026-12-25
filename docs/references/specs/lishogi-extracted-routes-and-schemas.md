# Lishogi Board API — Rutas y Esquemas Extraídos del Código Fuente

> Generado automáticamente por `scripts/fetch-docs-and-pdfs.sh` desde `forks/lishogi` (`e323276`).

## Rutas Relevantes (`conf/routes`)
```text
GET   /api/tv/channels                 controllers.Tv.channels
GET   /api/tv/feed                     controllers.Tv.feed
GET   /api/tv/:chanKey                 controllers.Tv.apiGamesChannel(chanKey: String)
GET   /api/stream/:username/mod        controllers.User.mod(username: String)
GET   /api/streamer/featured           controllers.Streamer.featured
GET   /api/puzzle/daily                controllers.Puzzle.apiDaily
GET   /api/puzzle/activity             controllers.Puzzle.activity
GET   /api/puzzle/dashboard/:days      controllers.Puzzle.apiDashboard(days: Int)
POST  /api/stream/games-by-users       controllers.Api.gamesByUsersStream
GET   /api/stream/event                controllers.Api.eventStream
GET   /api/account                     controllers.Account.apiMe
GET   /api/account/playing             controllers.Account.apiNowPlaying
GET   /api/account/email               controllers.Account.apiEmail
GET   /api/account/kid                 controllers.Account.apiKid
POST  /api/account/kid                 controllers.Account.apiKidPost
GET   /api/account/preferences         controllers.Pref.apiGet
POST  /api/challenge/ai                controllers.Setup.apiAi
POST  /api/challenge/open              controllers.Challenge.openCreate
POST  /api/challenge/:user             controllers.Challenge.apiCreate(user: String)
POST  /api/challenge/$id<\w{8}>/accept  controllers.Challenge.apiAccept(id: String)
POST  /api/challenge/$id<\w{8}>/decline controllers.Challenge.apiDecline(id: String)
GET   /api/board/game/stream/:id        controllers.PlayApi.boardGameStream(id: String)
POST  /api/board/game/:id/move/:usi     controllers.PlayApi.boardMove(id: String, usi: String, offeringDraw: Option[Boolean] ?= None)
POST  /api/board/seek                   controllers.Setup.boardApiHook
POST  /api/board/*cmd                   controllers.PlayApi.boardCommand(cmd: String)
GET   /api/board/*cmd                   controllers.PlayApi.boardCommandGet(cmd: String)
GET   /oauth                           controllers.OAuth.authorize
POST  /oauth                           controllers.OAuth.authorizeApply
POST  /oauth/revoke-client             controllers.OAuth.revokeClient
POST  /api/token                       controllers.OAuth.tokenApply
DELETE /api/token                      controllers.OAuth.tokenRevoke
GET   /account/oauth/token             controllers.OAuthToken.index
GET   /account/oauth/token/create      controllers.OAuthToken.create
POST  /account/oauth/token/create      controllers.OAuthToken.createApply
POST  /account/oauth/token/:id/delete  controllers.OAuthToken.delete(id: String)
```

## Regla de Relojes Mínimos (`modules/game/src/main/Game.scala`)
```scala
  def validId(id: ID) = idRegex matches id

  private val boardApiRatedMinClock  = lila.game.clock.Clock.Config(15 * 60, 0, 0, 0)
  private val boardApiCasualMinClock = lila.game.clock.Clock.Config(5 * 60, 0, 0, 0)

  def isBoardCompatible(game: Game): Boolean =
    game.clock.fold(true) { c =>
      isBoardCompatible(c.config, game.mode)
    }
  def isBoardCompatible(clock: Clock.Config, mode: Mode): Boolean =
    if (mode.rated) clock.estimateTotalTime >= boardApiRatedMinClock.estimateTotalTime
    else clock.estimateTotalTime >= boardApiCasualMinClock.estimateTotalTime

  def isBotCompatible(game: Game): Boolean =
    (game.hasAi || game.source.contains(Source.Friend)) && !game.isVeryVeryFast

  def isBoardOrBotCompatible(game: Game) =
    isBoardCompatible(game) || isBotCompatible(game)

  private[game] val someEmptyClockHistory = Some(ClockHistory())

  def make(
      position: Position,
```

## Esquema NDJSON `gameFull` y `gameState` (`modules/bot/src/main/BotJsonView.scala`)
```scala
package lila.bot

import play.api.i18n.Lang
import play.api.libs.json._

import lila.common.Json.jodaWrites
import lila.game.FairyConversion
import lila.game.Game
import lila.game.JsonView._
import lila.game.Pov

final class BotJsonView(
    lightUserApi: lila.user.LightUserApi,
    rematches: lila.game.Rematches,
) {

  def gameFull(game: Game)(implicit lang: Lang): JsObject =
    gameImmutable(game) ++ Json.obj(
      "type"  -> "gameFull",
      "state" -> gameState(game),
    )

  // Everything marked backwards will be removed at some point
  def gameImmutable(game: Game)(implicit lang: Lang): JsObject = {
    val sentePov    = playerJson(game.sentePov)
    val gotePov     = playerJson(game.gotePov)
    val initialSfen = game.initialSfen.fold("startpos")(_.value)
    Json
      .obj(
        "id"          -> game.id,
        "variant"     -> game.variant,
        "clock"       -> game.clock.map(_.config),
        "speed"       -> speedKeyBc(game), // backwards support
        "perf"        -> Json.obj("name" -> game.perfType.trans),
        "rated"       -> game.rated,
        "createdAt"   -> game.createdAt,
        "sente"       -> sentePov,
        "white"       -> sentePov,         // backwards support
        "gote"        -> gotePov,
        "black"       -> gotePov,          // backwards support
        "initialSfen" -> initialSfen,
        "initialFen"  -> initialSfen,      // backwards support
      )
      .add(
        "fairyInitialSfen" -> (FairyConversion.validVariant(game.variant) option
          game.initialSfen.fold("startpos") { sfen =>
            FairyConversion.makeFairySfen(game.variant, sfen).map(_.value) | sfen.value
          }),
      )
      .add("tournamentId" -> game.tournamentId)
      .add("arrangementId" -> game.arrangementId)
  }

  def gameState(game: Game): JsObject = {
    Json
      .obj(
        "type"   -> "gameState",
        "moves"  -> game.usis.map(_.usi).mkString(" "),
        "btime"  -> millisOf(game.sentePov),
        "wtime"  -> millisOf(game.gotePov),
        "binc"   -> game.clock.??(_.config.increment.millis),
        "winc"   -> game.clock.??(_.config.increment.millis),
        "byo"    -> game.clock.??(_.config.byoyomi.millis),
        "sdraw"  -> game.sentePlayer.isOfferingDraw,
        "gdraw"  -> game.gotePlayer.isOfferingDraw,
        "status" -> game.status.name,
      )
      .add(
        "fairyMoves" -> FairyConversion.makeFairyUsiList(game.variant, game.usis, game.initialSfen),
      )
      .add("winner" -> game.winnerColor)
      .add("rematch" -> rematches.getAcceptedId(game.id))
  }

  def chatLine(username: String, text: String, player: Boolean) =
    Json.obj(
      "type"     -> "chatLine",
      "room"     -> (if (player) "player" else "spectator"),
      "username" -> username,
      "text"     -> text,
    )

  private def playerJson(pov: Pov) = {
    val light = pov.player.userId flatMap lightUserApi.sync
    Json
      .obj()
      .add("aiLevel" -> pov.player.aiLevel)
      .add("id" -> light.map(_.id))
      .add("name" -> light.map(_.name))
      .add("title" -> light.map(_.title))
      .add("rating" -> pov.player.rating)
      .add("provisional" -> pov.player.provisional)
  }

  private def millisOf(pov: Pov): Int =
    pov.game.clock
      .map(_.currentClockFor(pov.color).time.millis.toInt)
      .orElse(pov.game.correspondenceClock.map(_.remainingTime(pov.color).toInt * 1000))
      .getOrElse(Int.MaxValue)

  private def speedKeyBc(g: Game): String =
    if (g.isCorrespondence) "correspondence"
    else if (g.isVeryVeryFast) "ultraBullet"
    else if (g.isVeryFast) "bullet"
    else if (g.isFast) "blitz"
    else if (g.isSlow) "rapid"
    else "classical"

  implicit private val clockConfigWriter: OWrites[lila.game.clock.Clock.Config] = OWrites { c =>
    Json.obj(
      "initial"   -> c.limit.millis,
      "increment" -> c.increment.millis,
      "byoyomi"   -> c.byoyomi.millis,
      "periods"   -> c.periodsTotal,
    )
  }
}
```

## Scopes OAuth2 (`modules/oauth/src/main/OAuthScope.scala`)
```scala
package lila.oauth

sealed abstract class OAuthScope(val key: String, val name: String) {
  override def toString = s"Scope($key)"
}

object OAuthScope {

  object Preference {
    case object Read  extends OAuthScope("preference:read", "Read preferences")
    case object Write extends OAuthScope("preference:write", "Write preferences")
  }

  object Email {
    case object Read extends OAuthScope("email:read", "Read email address")
  }

  object Challenge {
    case object Read  extends OAuthScope("challenge:read", "Read incoming challenges")
    case object Write extends OAuthScope("challenge:write", "Create, accept, decline challenges")
  }

  object Study {
    case object Read extends OAuthScope("study:read", "Read private studies and broadcasts")
    case object Write
        extends OAuthScope("study:write", "Create, update, delete studies and broadcasts")
  }

  object Tournament {
    case object Write extends OAuthScope("tournament:write", "Create tournaments")
  }

  object Puzzle {
    case object Read extends OAuthScope("puzzle:read", "Read puzzle activity")
  }

  object Team {
    case object Read  extends OAuthScope("team:read", "Read private team information")
    case object Write extends OAuthScope("team:write", "Join, leave, and manage teams")
  }

  object Msg {
    case object Write extends OAuthScope("msg:write", "Send private messages to other players")
  }

  object Board {
    case object Play extends OAuthScope("board:play", "Play games with the board API")
  }

  object Bot {
    case object Play extends OAuthScope("bot:play", "Play games with the bot API")
  }

  object Web {
    case object Login extends OAuthScope("web:login", "Create authenticated website sessions")
  }

  case class Scoped(user: lila.user.User, scopes: List[OAuthScope])

  type Selector = OAuthScope.type => OAuthScope

  val all = List(
    Preference.Read,
    Preference.Write,
    Email.Read,
    Challenge.Read,
    Challenge.Write,
    Study.Read,
    Study.Write,
    Tournament.Write,
    Puzzle.Read,
    Team.Read,
    Team.Write,
    Msg.Write,
    Board.Play,
    Bot.Play,
    Web.Login,
  )

  def isWeb(scope: OAuthScope) = scope.key startsWith "web:"

  val allButWeb = all.filterNot(isWeb)

  val byKey: Map[String, OAuthScope] = all.map { s =>
    s.key -> s
  } toMap

  val grantableByKey: Map[String, OAuthScope] = allButWeb.map { s =>
    s.key -> s
  } toMap

  def keyList(scopes: Iterable[OAuthScope]) = scopes.map(_.key) mkString ", "

  def select(selectors: Iterable[OAuthScope.type => OAuthScope]) =
    selectors.map(_(OAuthScope)).toList

  import reactivemongo.api.bson._

  import lila.db.dsl._
  implicit private[oauth] val scopeHandler: BSONHandler[OAuthScope] = tryHandler[OAuthScope](
    { case b: BSONString => OAuthScope.byKey.get(b.value) toTry s"No such scope: ${b.value}" },
    s => BSONString(s.key),
  )
}
```
