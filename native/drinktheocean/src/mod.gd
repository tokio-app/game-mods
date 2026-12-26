extends Node
## Tokio for Drink the Ocean, the part inside the game: a node of its own beside the game's scene, which the DLL makes
## at the first frame. run() does what a viewer sent. The screen says what each event did, in the game's own stickers,
## and what still runs, in rows like the game's own boosts.
##
## This is a release build of Godot: calling something typed that isn't there, or was freed, takes the whole game down
## without an error. So what's used of the game is checked at the start (NEEDS), and nodes that may be gone before each
## use.

## What this uses of the game's own, by where it is: a game update that renames one of them turns the mod off instead
## of crashing the game. src/game.rs has a test that this list is whole.
const NEEDS := {
	"/root/Game": [
		"GOALS", "WATER_INCOME_PER_LITRE", "_change_wallet", "_take_water", "add_bonus", "avg_sip", "belly", "belly_cap",
		"boost_on", "boosts", "drunk", "finished", "flush_time", "fmt_of", "goal", "helper_rate", "income_mult",
		"save_enabled", "save_game", "sip_boost", "sip_rate", "tool", "wallet", "water_left",
	],
	"/root/SteamBridge": ["ASCENDING_BOARDS", "LEADERBOARDS", "_posted"],
	"/root/Main/UI": [
		"_boost_chips", "_load_icon", "_prize_pop", "_sfx_stinger", "f_bold", "float_gain", "hud",
		"puff_belly", "wallet_big",
	],
	"/root/Main/World": ["_terrain_mat", "ground_y", "water", "water_y"],
	"/root/Main/World/Flotsam": ["drop_point", "send_pelican"],
	"/root/Main/World/Helpers": [
		"_animate_black_hole", "_animate_spout", "_animate_sun", "_layout_r", "_make", "_pipe_mesh",
		"shore_at", "stretch",
	],
	"/root/Main/World/Player": [
		"GRAVITY", "JUMP", "WATER_JUMP_SOUND", "_apply_look", "_sfx_horn", "cam", "flotsam", "input_enabled", "pitch",
		"respawn", "sfx_pour", "yaw",
	],
	"/root/Main/WorldEnvironment": ["environment"],
	"/root/Main/Sun": ["light_energy"],
}
## The same for the game's kraken, once the first one is there.
const EYE_NEEDS := [
	"_face", "_groan", "_looked", "_root", "_state", "_stay", "_t", "auto", "player", "world",
]
const EYE := "res://scripts/kraken_eye.gd"

const INK := Color(0.0902, 0.1255, 0.1804)
const HELP := Color(0.4706, 0.9412, 0.5725)
const TROUBLE := Color(1.0, 0.6235, 0.7216)
const GOLD := Color(1.0, 0.80, 0.18)

# The most messages at once, and the seconds each stays
const MESSAGES := 6
const STAYS := 5.0

# Seconds the water a viewer takes needs to go, and the sea to swing. Metres it drops or swells meanwhile: its real
# height hardly moves for hours
const POUR := 3.0
const SWING := 5.0
const DROP := -1.8
const SWELL := 0.9

## The game's own boosts: a viewer's seconds add up, where the game keeps the longest.
const BOOSTS := {
	"bottomless": "up_belly", "lucky_sips": "up_crit", "giant_sips": "t_thin_straw", "sale": "up_discount",
	"sea_horn": "ui_horn",
}
const GAMES_NAME := {
	"bottomless": "bottomless", "lucky_sips": "crits", "giant_sips": "giant", "sale": "sale", "sea_horn": "crew3",
}
## Our own effects that last some seconds, and what their badge shows.
const TIMED := {
	"blackout": "🌑", "upside_down": "🙃", "freeze": "🧊", "reverse_controls": "🔀", "dizzy": "💫",
	"kraken": "🐙", "tunnel_vision": "🔭", "earthquake": "🌋", "high_jump": "🦘", "low_gravity": "🪶",
	"thin_straw": "🥤",
	"fast_walk": "🏃", "slow_walk": "🐌", "slippery": "🍌", "jumping": "🐇", "reverse_look": "👀",
}
## What there has to be water for, as for every lent helper.
const NEEDS_SEA := [
	"treasure", "sea_down", "sea_up", "kraken", "drink_or_lose", "giant_sips", "lucky_sips", "bottomless", "thin_straw",
	"sea_horn",
]
# How many times as fast they walk, how much of the game's grip slippery ground leaves, how fast they're launched and
# pushed, in metres a second, and how long a spin takes, with its turns
const FAST := 2.5
const SLOW := 0.4
const GRIP := 0.08
const LAUNCH := 26.0
const PUSH := 18.0
const HIGH_JUMP := 19.0
const SPIN_TIME := 1.5
const SPIN_TURNS := 2.0
# The sea's dare: the seconds to drink it in, and how much: this part of what the player's hands could drink in that
# time, if every belly also cost this many seconds of walking to the toilet and back. Its storm comes up near the end
const DARE_TIME := 60.0
const DARE_HARD := 0.8
const DARE_TRIP := 16.0
const DARE_STORM := 15.0
# A jackpot at the toilet, in the money this share of the goal's litres is worth
const JACKPOT := 0.1
# The temple in the middle of the bay, in metres from there to the end of its stairs. The sea sinks as it's drunk: the
# water's edge goes from 270 metres to 50, and at the last goal the bay is only a ring around this
const TEMPLE := 37.0
# Metres from the shore the kraken comes up at, and its size: the game's is 16, and only shows its head. Its body is 1.6
# times that to each side, and the last goals' water has no room for a big one
const KRAKEN_FAR := 120.0
const KRAKEN_SIZE := 10.0
const KRAKEN_LEAST := 5.0
const KRAKEN_WIDE := 1.6
## Another gift brings another beside the first, up to three: how far around the bay each is, in radians, how many
## metres farther out, and the side of the temple it's on once that's in the way.
const KRAKEN_PLACES := [[0.0, 0.0, 1.0], [0.60, 16.0, -1.0], [-0.60, 16.0, -1.0]]
## The take of one that comes: from which second after it's called, where the camera flies to (metres toward it, to
## the side, and up, from the player; or from the shore, out over the water), how high on the kraken it looks, and
## how wide it sees, in degrees. It takes its time from one to the next, and then goes back into the player's eyes.
const TAKE := [
	{"from": 0.0, "ahead": -3.0, "aside": 0.0, "up": 2.4, "aim": 7.0, "wide": 64.0},
	{"from": 1.5, "shore": 14.0, "aside": 7.0, "up": 5.6, "aim": 11.0, "wide": 46.0},
	{"from": 4.3, "ahead": -9.0, "aside": -5.0, "up": 9.0, "aim": 19.0, "wide": 76.0},
	{"from": 7.0, "ahead": 1.0, "aside": 0.0, "up": 2.6, "aim": 12.0, "wide": 70.0},
]
const TAKE_ENDS := 8.3
const TAKE_BACK := 1.4
# Seconds after it's called until the first arm shoots up, and between two of them
const ARMS_AT := 4.8
const ARMS_PACE := 0.24
## The kraken's visit, always the same: it's the dear one. It comes up with a wall of water, its arms shoot out and
## send off another, it spits ink, blows, and takes some of the player's money. How long each part takes, once its
## arms are out.
const KRAKEN_SHOW := [["slam", 4.2], ["ink", 2.0], ["blow", 3.0], ["heist", 2.8]]
# The percentage of what the player drank that its two walls of water wash back into the sea, a bit with every metre
# they come closer, and the one of their money it takes
const KRAKEN_WATER := 25.0
const KRAKEN_MONEY := 10.0
const KRAKEN_INK := 9.0
# The seconds until then, and the ones it takes to be gone again
const KRAKEN_COMES := ARMS_AT + 8 * ARMS_PACE + 0.4
const KRAKEN_GOES := 3.0
# How fast a wall of water comes, and throws the player inland and up
const WAVE_SPEED := 36.0
const WAVE_OUT := 17.0
const WAVE_UP := 8.0
const WAVE_CARRY := 14.0

## The game's helpers, in its own order, each lent by its own action (whale_lend). It's the real one on the screen,
## but not one the player owns, so nothing of it is ever saved. A real whale would drink a new player's next dozen
## goals: every lent one takes this share of the goal a second.
const HELPERS := [
	"crab", "pelican", "camel", "robot", "pump", "whale", "vacuum", "tanker", "spout", "sun", "hole", "ufo",
	"multistraw",
]
const THIRST := 0.01
# How many of one kind there may be at once. A gift more keeps the one that would leave first
const GUESTS := 6
## How big each is on film: from its middle to its edge, how high its middle is, and its viewer's name, in metres.
const SHOWN := {
	"crab": [1.2, 0.5, 1.6], "pelican": [2.0, 1.2, 3.2], "camel": [2.8, 1.9, 4.3], "robot": [1.5, 1.1, 2.8],
	"pump": [3.6, 3.0, 6.6], "whale": [13.0, 1.0, 7.5], "vacuum": [3.2, 2.2, 5.0], "tanker": [15.0, 4.0, 14.0],
	"spout": [26.0, 30.0, 56.0], "sun": [50.0, 0.0, 53.0], "hole": [62.0, 0.0, 70.0], "ufo": [7.0, 0.0, 5.0],
	"multistraw": [36.0, 34.0, 66.0],
}
## The film of the ones that come: how many degrees a second it turns on the way to one, the least and most seconds
## for that, how long it stays, the seconds of free play before the next film, and how many one film shows at most.
const SHOW_TURN := 80.0
const SHOW_WAY := [0.9, 2.0]
const SHOW_STAY := 1.3
const SHOW_GAP := 8.0
const SHOW_MOST := 3
# Where the next of a kind goes, on a circle in sixths, or beside the first: the farther ones need more room
const ROUND := [0, 3, 1, 4, 2, 5]
const ASIDE := [0, 1, -1, 2, -2, 3]

## Something that moves with weight: it starts and stops softly, wherever it's sent.
class Glide:
	var now := Vector3.ZERO
	var speed := Vector3.ZERO

	func to(goal: Vector3, seconds: float, dt: float) -> Vector3:
		var w := 2.0 / seconds
		var x := w * dt
		var k := 1.0 / (1.0 + x + 0.48 * x * x + 0.235 * x * x * x)
		var off := now - goal
		var push := (speed + off * w) * dt
		speed = (speed - push * w) * k
		now = goal + (off + push) * k
		return now


## A kraken on its visit.
class Beast:
	# The game's own, which only looks. None until it first comes
	var eye: Node3D
	var size := KRAKEN_SIZE
	var since := 0.0
	# Whether its head is out, the seconds since its arms went up to slam, and what it still does
	var out := false
	var slam := -1.0
	var acts := []
	var act_in := 0.0

	func here() -> bool:
		return is_instance_valid(eye) and eye._state != 0

	func up() -> bool:
		return is_instance_valid(eye) and eye._state in [1, 2]


## A wall of water on its way to the beach. It washes a share of what the player drank back into the sea, a bit with
## every metre it comes closer, and may take as much of their money. Two may do it together, one after the other.
class Wave:
	# Where it rises, in how many seconds, and how far it goes
	var from := Vector3.ZERO
	var wait := 0.0
	var reach := 0.0
	# How far and how high it is by now, and whether it hit the player
	var wall: MeshInstance3D
	var far := 24.0
	var tall := 0.0
	var hit := false
	# How big it is: 1 for the whole thing
	var size := 1.0
	# The share, from 0 to 1, whether it takes money too, and which of how many waves this is
	var share := 0.0
	var coins := false
	var part := 0
	var parts := 1


# Whether the screen's part is made, and what of the game's is missing: with something missing nothing runs
var built := false
var missing := ""
var game: Node
var steam: Node
var ui: Node
var helpers: Node3D
var player: CharacterBody3D
var cam: Camera3D

# What runs, by action: seconds left, the most it had, and its row on the screen
var running := {}
var layer: CanvasLayer
var messages: VBoxContainer
var rows: VBoxContainer
# The dare's clock while there is one, and its ticking
var big: VBoxContainer
var tick: AudioStreamPlayer
var fog: MeshInstance3D
var held := {}
var world: Node3D
# The krakens, by their place, and where around the bay the first came up. The one the camera is turned to, for how long
var beasts: Array[Beast] = [Beast.new(), Beast.new(), Beast.new()]
var kraken_at := 0.0
var watched: Beast
# The camera of the take, while there is one: where it is, what it looks at and how wide (its x), and how much it's
# back in the player's eyes
var film: Camera3D
var film_at := Glide.new()
var film_aim := Glide.new()
var film_wide := Glide.new()
var film_lift := Glide.new()
var film_back := 0.0
var film_side := 1.0
# The lent helpers it still shows, while it isn't a kraken's film, and when the last such film was over
var film_guests := false
var showing := []
var shown_at := -100.0
# Its way to the next of them, or back: from where, looking where (pitch, yaw and roll) and how wide, the seconds it
# takes (none yet: it's about to leave) and the ones since it left
var way_at := Vector3.ZERO
var way_look := Vector3.ZERO
var way_wide := 0.0
var way_time := 0.0
var way_since := 0.0
var bars: Array[ColorRect] = []
# The ink on the screen, and the seconds left of it
var ink: ColorRect
var ink_left := 0.0
# Their weather: how much of a storm there is, the light without one, when the lightning is, and how much shakes
var storm := 0.0
var light := {}
var flashes := []
var shake := 0.0
# What flies around, and the walls of water
var stage: Node3D
var waves: Array[Wave] = []
# The player's own tool while they hold a borrowed one, else below zero, and whether they have it back, as in a menu
var own_tool := -1
var lent_back := false
# Whether we keep the game from saving, and whether it would otherwise
var saves_off := false
var saves_own := true
# All the litres that waves gave back to the sea, what they left drunk by our last frame, and when the last wave with
# viewers' water leaves
var given_back := 0.0
var drunk_was := 0.0
var refill_at := 0.0
# Litres viewers still take out of the sea, and how many a second
var sea := 0.0
var sea_speed := 0.0
# How far the sea shows over or under its real height, in metres, and the seconds of it left
var tide := 0.0
var tide_left := 0.0
var clock := 0.0
# Where they looked (yaw and pitch) and how fast they went after our last frame, and the seconds of spinning left
var look_was := Vector2.ZERO
var speed_was := Vector3.ZERO
var spin_left := 0.0
# How fast something carries the player, in metres a second, on top of what the game lets them do
var carry := Vector3.ZERO
var on_floor := false


func _ready() -> void:
	# After the player, the camera and the screen had their frame
	process_mode = Node.PROCESS_MODE_ALWAYS
	process_priority = 1000
	process_physics_priority = 1000


func _exit_tree() -> void:
	if there():
		clear()


## The game's own nodes. They're new when it loads its scene again; false while it has none, or lacks something.
func find() -> bool:
	if missing:
		return false
	for path in NEEDS:
		var node := get_node_or_null(path)
		if node == null:
			# Still loading, as at the start
			return false
		for part in NEEDS[path]:
			if not (part in node or node.has_method(part)):
				missing = "%s.%s" % [path.get_file(), part]
				return false
	game = get_node("/root/Game")
	steam = get_node("/root/SteamBridge")
	ui = get_node("/root/Main/UI")
	world = get_node("/root/Main/World")
	helpers = get_node("/root/Main/World/Helpers")
	player = get_node("/root/Main/World/Player")
	cam = player.cam
	if not built:
		build()
	return true


## The mod's part of the screen, over the game's own.
func build() -> void:
	built = true
	layer = CanvasLayer.new()
	layer.layer = ui.layer
	add_child(layer)
	messages = VBoxContainer.new()
	messages.set_anchors_and_offsets_preset(Control.PRESET_CENTER_TOP)
	messages.grow_horizontal = Control.GROW_DIRECTION_BOTH
	messages.offset_top = 100.0
	messages.add_theme_constant_override("separation", 9)
	messages.mouse_filter = Control.MOUSE_FILTER_IGNORE
	layer.add_child(messages)
	rows = VBoxContainer.new()
	rows.set_anchors_and_offsets_preset(Control.PRESET_CENTER_RIGHT)
	rows.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	rows.grow_vertical = Control.GROW_DIRECTION_BOTH
	rows.offset_left = -40.0
	rows.offset_right = -40.0
	rows.add_theme_constant_override("separation", 8)
	layer.add_child(rows)
	tick = AudioStreamPlayer.new()
	tick.stream = player.sfx_pour.stream
	tick.bus = player.sfx_pour.bus
	add_child(tick)


## Keeps this game off Steam's leaderboards, where runs that viewers helped would be unfair to everyone else. It sends
## a score only when it's better than the last one it sent: nothing is better than these.
func keep_off_leaderboards() -> void:
	for board in steam.LEADERBOARDS:
		steam._posted[board] = 0 if board in steam.ASCENDING_BOARDS else 0x7fffffff


## Ends all that runs, at once.
func clear() -> void:
	cut_film()
	for action in running.keys():
		end(action)
	for beast in beasts:
		if is_instance_valid(beast.eye):
			beast.eye.queue_free()
	if is_instance_valid(stage):
		stage.queue_free()
	forget()
	weather(0.0, 1.0)


## The game loads its scene again, as for another save, and what we had on it goes with the last one. The rest is ours
## to end.
func lose() -> void:
	# It may not be freed yet
	film = null
	if running.has("thin_straw"):
		end("thin_straw")
	for r in running.values():
		r.row.queue_free()
	running.clear()
	set_controls()
	for bar in bars:
		bar.queue_free()
	bars.clear()
	light.clear()
	forget()


## What was still to come of the events.
func forget() -> void:
	showing.clear()
	waves.clear()
	if is_instance_valid(ink):
		ink.queue_free()
	ink_left = 0.0
	sea = 0.0
	tide_left = 0.0
	carry = Vector3.ZERO
	spin_left = 0.0
	shake = 0.0
	storm = 0.0


func _notification(what: int) -> void:
	if what == NOTIFICATION_WM_CLOSE_REQUEST and running.has("thin_straw"):
		end("thin_straw")
		game.save_game()


## Keeps the game from saving while the player holds a tool that isn't theirs. It saves itself every 5 seconds, so the
## last one is from right before.
func set_saves() -> void:
	var off := own_tool >= 0 and not lent_back
	if off == saves_off:
		return
	saves_off = off
	if off:
		game.save_game()
		saves_own = game.save_enabled
	game.save_enabled = saves_own and not off


## What a viewer sent. "ok" when it's done, else why not: a code, then a detail for the log. An error in here ends it
## with "", which the DLL takes for a failure.
func run(action: String, amount: int, who: String, cause: String, called: String, text: String) -> String:
	if missing:
		return "failed: This version of the game has no %s: the mod needs an update." % missing
	if not built:
		return "busy: The game is loading."
	if not playing():
		return "busy: The game is paused, or a menu is open."
	if game.finished and needs_sea(action):
		return "not_now: The ocean is empty."
	var good := BOOSTS.has(action) or action in [
		"high_jump", "low_gravity", "sea_down", "give_money", "cash", "treasure", "toilet_jackpot", "rescue",
		"fast_walk",
	] or lent(action) >= 0
	if BOOSTS.has(action):
		var id: String = GAMES_NAME[action]
		game.boosts[id] = float(game.boosts.get(id, 0.0)) + amount
		start(action, called, float(game.boosts[id]), good)
		if action == "sea_horn":
			player._sfx_horn.play()
	elif action == "kraken":
		var free := beasts.filter(func(beast): return not beast.here())
		if free.is_empty():
			return "busy: Three krakens are here already."
		var why := call_kraken(free[0])
		if why:
			return why
		var show: float = KRAKEN_SHOW.reduce(func(all, act): return all + act[1], 0.0)
		start(action, called, KRAKEN_COMES + show + KRAKEN_GOES, false)
	elif action == "rescue":
		# But the krakens stay, with their ink: they're the dear ones
		var troubles := running.keys().filter(func(on): return on != "kraken" and not running[on].good)
		if troubles.is_empty():
			return "not_now: Nothing bothers the player."
		for on in troubles:
			end(on, true)
	elif action == "drink_or_lose":
		if running.has(action):
			return "busy: One runs already."
		start(action, text, DARE_TIME, false)
		running[action].merge({
			"share": minf(amount, 100.0) / 100.0, "litres": fair_litres(), "from": all_drunk(),
		})
	elif action == "thin_straw" and not running.has(action) and game.tool == 0:
		return "not_now: The player has the thin straw already."
	elif lent(action) >= 0:
		lend(action, called, amount, who)
	elif TIMED.has(action):
		var left: float = running[action].left if running.has(action) else 0.0
		start(action, called, left + amount, good)
	else:
		var why := at_once(action, amount)
		if why:
			return why
	say(who, cause, text, good)
	return "ok"


## The ones that don't last. "" when done, else why not.
func at_once(action: String, amount: int) -> String:
	match action:
		"sea_down", "sea_up":
			if action == "sea_up":
				# Of what they drank: the next goal may be ten times all of it
				if game.drunk <= 0.0:
					return "not_now: The sea is full."
				refill(minf(amount, 100.0) / 100.0)
			else:
				# Of the goal the player sees, since the litres go from ten to a sextillion
				sea += goal_litres() * amount / 100.0
				sea_speed = sea / POUR
				tide = DROP
				tide_left = SWING
		"launch":
			throw(Vector3(player.velocity.x, player.JUMP, player.velocity.z))
			carry.y = LAUNCH
		"push":
			var to := randf() * TAU
			throw(Vector3(0.0, 7.0, 0.0))
			carry.x = cos(to) * PUSH
			carry.z = sin(to) * PUSH
		"spin":
			spin_left += SPIN_TIME
		"to_start":
			carry = Vector3.ZERO
			player.respawn()
			soak()
		"fill_belly":
			if game.belly >= game.belly_cap() * 0.98:
				return "busy: The belly is full already."
			game.belly = game.belly_cap()
			ui.puff_belly()
		"give_money":
			money(amount)
		"treasure":
			# A pelican brings it, and the player has to fetch it
			if not player.flotsam.send_pelican("chest", player.flotsam.drop_point(1.0), 0.0):
				return "busy: The sea has no room for another treasure."
		"toilet_jackpot":
			var prize: float = goal_litres() * JACKPOT * game.WATER_INCOME_PER_LITRE * game.income_mult()
			game.add_bonus(prize)
			ui._prize_pop(prize, 1)
			spray_coins(get_viewport().get_visible_rect().size / 2.0)
		"cash", "steal_money", "robbery":
			if game.wallet <= 0.0:
				return "not_now: The player has no money."
			var part: float = game.wallet * amount / 100.0
			money(part if action == "cash" else -float(amount) if action == "steal_money" else -part)
		_:
			return "unknown_action: Unknown action \"%s\"." % action
	return ""


## More money, or less when it's below zero.
func money(more: float) -> void:
	if more >= 0.0:
		game.add_bonus(more)
	else:
		more = -minf(-more, game.wallet)
		game._change_wallet(more)
	float_money(more)


## The game's own number floating at the wallet.
func float_money(more: float) -> void:
	ui.float_gain(more, 0.0, HELP if more >= 0.0 else TROUBLE, 30, true, 1.6)
	# The game only ever adds: it would say "+−$1.00"
	for number in ui.wallet_big.get_children():
		if number is Label:
			number.text = number.text.replace("+−", "−")


## Coins bursting out of a place on the screen. The game has its own (_coin_spray), but that one needs something it only
## makes for the first prize at a toilet, and takes the game down before that.
func spray_coins(from: Vector2) -> void:
	var look := StyleBoxFlat.new()
	look.bg_color = GOLD
	look.border_color = INK
	look.set_border_width_all(3)
	look.set_corner_radius_all(13)
	for i in 30:
		var coin := Panel.new()
		coin.add_theme_stylebox_override("panel", look)
		coin.mouse_filter = Control.MOUSE_FILTER_IGNORE
		coin.size = Vector2(26, 26)
		coin.pivot_offset = coin.size / 2.0
		coin.position = from - coin.pivot_offset
		layer.add_child(coin)
		var out := Vector2.from_angle(randf() * TAU) * randf_range(90.0, 340.0)
		var turns := randf_range(5.0, 12.0)
		var fly := coin.create_tween()
		fly.tween_method(func(k: float):
			# Out, slower and slower, and down, faster and faster
			coin.position = from - coin.pivot_offset + out * (1.0 - pow(1.0 - k, 2.0)) + Vector2.DOWN * 420.0 * k * k
			coin.scale.x = maxf(absf(cos(k * turns)), 0.15)
			coin.modulate.a = minf(1.0, 4.0 * (1.0 - k))
		, 0.0, 1.0, randf_range(0.8, 1.2))
		fly.tween_callback(coin.queue_free)


## Whether the game's scene is there. One that makes room for another is out of the tree first, and then freed.
func there() -> bool:
	return is_instance_valid(player) and player.is_inside_tree()


func playing() -> bool:
	return there() and player.input_enabled and not get_tree().paused


func needs_sea(action: String) -> bool:
	return action in NEEDS_SEA or lent(action) >= 0


## All that was ever drunk in this run, also what waves gave back.
func all_drunk() -> float:
	return game.drunk + given_back


## Viewers fill the sea up again: a wave brings the water, bigger with more of it. What comes before the next one has
## left goes with it, so many small gifts don't make many waves.
func refill(share: float) -> void:
	for wave in waves:
		if wave.parts == 1 and wave.wait > 0.0:
			wave.share = 1.0 - (1.0 - wave.share) * (1.0 - share)
			return
	refill_at = maxf(refill_at + 1.7, clock)
	send_wave(sea_spot(), share, 0, 1, refill_at - clock)


## Where things come up before the player: straight out from the beach.
func sea_spot() -> Vector3:
	return in_bay(atan2(player.global_position.z, player.global_position.x), KRAKEN_FAR, 10.0)


## What the player has to drink to win the dare. It goes by their own straw, belly and helpers, without what viewers
## lend them, so it's as hard for a new player as for one who drinks lakes. What their helpers drink anyway is on top.
func fair_litres() -> float:
	var belly: float = game.belly_cap()
	var seconds: float = belly / (game.sip_rate() / game.sip_boost()) + DARE_TRIP + game.flush_time()
	var by_hand := DARE_TIME / seconds * belly * DARE_HARD
	var by_helpers: float = DARE_TIME * game.helper_rate() / (3.0 if game.boost_on("crew3") else 1.0)
	return minf(by_hand + by_helpers, game.water_left() - game.avg_sip())


## They didn't make it: the sea takes the share back, in a storm with two walls of water.
func sea_wins(share: float) -> void:
	set_stage()
	flashes = [clock, clock + 0.2, clock + 1.8]
	shake = 2.2
	var at := sea_spot()
	splash_at(at, 2.8)
	for part in 2:
		send_wave(at, share, part, 2, 1.7 * part, true)
	if game.wallet > 0.0:
		float_money(-game.wallet * share)
		coins_to(at + Vector3.UP * 8.0)


# --- The screen


## What just happened: "Ana (Rose): Blackout 10 s".
func say(who: String, cause: String, text: String, good: bool) -> void:
	var from := "%s (%s)" % [who, cause] if who and cause else who + cause
	var sticker := new_sticker("%s: %s" % [from, text] if from else text, good)
	messages.add_child(sticker)
	messages.move_child(sticker, 0)
	var shown := messages.get_children().filter(func(m): return not m.has_meta("leaving"))
	for old in shown.slice(MESSAGES):
		leave(old)
	sticker.scale = Vector2(0.7, 0.7)
	(func(): sticker.pivot_offset = sticker.size / 2.0).call_deferred()
	var tween := sticker.create_tween()
	tween.tween_property(sticker, "scale", Vector2.ONE, 0.28).set_trans(Tween.TRANS_BACK).set_ease(Tween.EASE_OUT)
	tween.tween_interval(STAYS)
	tween.tween_callback(func(): leave(sticker))


func new_sticker(text: String, good: bool) -> PanelContainer:
	var sticker := PanelContainer.new()
	var look := StyleBoxFlat.new()
	look.bg_color = HELP if good else TROUBLE
	look.border_color = INK
	look.set_border_width_all(2)
	look.set_corner_radius_all(13)
	look.shadow_color = INK
	look.shadow_size = 1
	look.shadow_offset = Vector2(4, 4)
	look.content_margin_left = 18
	look.content_margin_right = 18
	look.content_margin_top = 5
	look.content_margin_bottom = 7
	sticker.add_theme_stylebox_override("panel", look)
	sticker.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	var label := Label.new()
	label.text = text
	label.add_theme_font_override("font", ui.f_bold)
	label.add_theme_font_size_override("font_size", 22)
	label.add_theme_color_override("font_color", INK)
	sticker.add_child(label)
	return sticker


func leave(sticker: Control) -> void:
	if sticker.has_meta("leaving"):
		return
	sticker.set_meta("leaving", true)
	var tween := sticker.create_tween()
	tween.tween_property(sticker, "modulate:a", 0.0, 0.25)
	tween.tween_callback(sticker.queue_free)


## A row for what runs: its name and seconds, and a badge whose ring empties.
func row(action: String, called: String, good: bool) -> HBoxContainer:
	var line := HBoxContainer.new()
	line.alignment = BoxContainer.ALIGNMENT_END
	line.size_flags_horizontal = Control.SIZE_SHRINK_END
	line.add_theme_constant_override("separation", 10)
	var label := Label.new()
	label.name = "Text"
	label.text = called
	label.add_theme_font_override("font", ui.f_bold)
	label.add_theme_font_size_override("font_size", 21)
	label.add_theme_color_override("font_color", Color.WHITE)
	label.add_theme_color_override("font_outline_color", INK)
	label.add_theme_constant_override("outline_size", 9)
	line.add_child(label)
	var badge := Control.new()
	badge.name = "Badge"
	badge.custom_minimum_size = Vector2(52, 52)
	badge.draw.connect(func():
		var c := badge.size / 2.0
		var r: Dictionary = running.get(action, {})
		var full: float = clampf(r.left / r.whole, 0.0, 1.0) if r else 0.0
		badge.draw_circle(c, 26.0, INK, true, -1.0, true)
		badge.draw_circle(c, 18.0, HELP if good else TROUBLE, true, -1.0, true)
		if full > 0.0:
			badge.draw_arc(c, 21.5, -PI / 2.0, -PI / 2.0 + TAU * full, 48, Color.WHITE, 4.0, true)
	)
	line.add_child(badge)
	if BOOSTS.has(action) or lent(action) >= 0:
		var icon := TextureRect.new()
		icon.texture = ui._load_icon(BOOSTS[action] if BOOSTS.has(action) else "g_" + HELPERS[lent(action)])
		icon.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		icon.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
		icon.size = Vector2(27, 27)
		icon.position = Vector2(12.5, 12.5)
		badge.add_child(icon)
	else:
		var icon := Label.new()
		icon.text = TIMED[action]
		icon.add_theme_font_override("font", ui.f_bold)
		icon.add_theme_font_size_override("font_size", 20)
		icon.size = Vector2(52, 52)
		icon.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		icon.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
		badge.add_child(icon)
	return line


## The dare's clock, big at the top: the seconds in a ring that empties, what's at stake, and the litres drunk so far.
func big_clock(called: String) -> VBoxContainer:
	var box := VBoxContainer.new()
	box.mouse_filter = Control.MOUSE_FILTER_IGNORE
	box.add_theme_constant_override("separation", -16)
	var face := Control.new()
	face.name = "Face"
	face.mouse_filter = Control.MOUSE_FILTER_IGNORE
	face.custom_minimum_size = Vector2(190, 190)
	face.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	face.pivot_offset = Vector2(95, 95)
	face.draw.connect(func():
		var c := Vector2(95, 95)
		var r: Dictionary = running.get("drink_or_lose", {})
		var full: float = clampf(r.left / r.whole, 0.0, 1.0) if r else 0.0
		face.draw_circle(c + Vector2(5, 5), 95.0, INK, true, -1.0, true)
		face.draw_circle(c, 95.0, INK, true, -1.0, true)
		face.draw_circle(c, 75.0, HELP if face.has_meta("saved") else TROUBLE, true, -1.0, true)
		if full > 0.0:
			face.draw_arc(c, 85.0, -PI / 2.0, -PI / 2.0 + TAU * full, 96, Color.WHITE, 11.0, true)
	)
	var digits := Label.new()
	digits.name = "Digits"
	digits.add_theme_font_override("font", ui.f_bold)
	digits.add_theme_font_size_override("font_size", 84)
	digits.add_theme_color_override("font_color", INK)
	digits.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	digits.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	face.add_child(digits)
	digits.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	box.add_child(face)
	var foot := VBoxContainer.new()
	foot.name = "Foot"
	foot.mouse_filter = Control.MOUSE_FILTER_IGNORE
	foot.add_theme_constant_override("separation", 10)
	var stake := new_sticker(called, false)
	stake.name = "Stake"
	foot.add_child(stake)
	var bar := Control.new()
	bar.name = "Bar"
	bar.mouse_filter = Control.MOUSE_FILTER_IGNORE
	bar.custom_minimum_size = Vector2(300, 42)
	bar.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	bar.set_meta("full", 0.0)
	var pills := []
	for color in [INK, Color(0.24, 0.31, 0.41), HELP]:
		var pill := StyleBoxFlat.new()
		pill.bg_color = color
		pill.set_corner_radius_all(21)
		pills.append(pill)
	bar.draw.connect(func():
		var whole := Rect2(Vector2.ZERO, bar.size)
		var inside := whole.grow(-6.0)
		var full: float = bar.get_meta("full")
		bar.draw_style_box(pills[0], Rect2(Vector2(4, 4), whole.size))
		bar.draw_style_box(pills[0], whole)
		bar.draw_style_box(pills[1], inside)
		if full > 0.0:
			inside.size.x = maxf(inside.size.x * full, inside.size.y)
			bar.draw_style_box(pills[2], inside)
	)
	var litres := Label.new()
	litres.name = "Litres"
	litres.add_theme_font_override("font", ui.f_bold)
	litres.add_theme_font_size_override("font_size", 22)
	litres.add_theme_color_override("font_color", Color.WHITE)
	litres.add_theme_color_override("font_outline_color", INK)
	litres.add_theme_constant_override("outline_size", 9)
	litres.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	litres.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	bar.add_child(litres)
	litres.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	foot.add_child(bar)
	box.add_child(foot)
	layer.add_child(box)
	box.set_anchors_and_offsets_preset(Control.PRESET_CENTER_TOP)
	box.grow_horizontal = Control.GROW_DIRECTION_BOTH
	box.offset_top = 100.0
	return box


## The clock's frame. It beats and ticks through the last ten seconds.
func tick_clock(r: Dictionary) -> void:
	var secs := ceili(r.left)
	var face: Control = r.row.get_node("Face")
	if secs != r.get("secs", -1):
		r.secs = secs
		face.get_node("Digits").text = str(secs)
		if secs <= 10:
			tick.pitch_scale = 1.0 if secs > 3 else 1.4
			tick.play()
	var beat := fmod(r.left, 1.0) if secs <= 10 else 0.0
	face.scale = Vector2.ONE * (1.0 + 0.16 * beat * beat * beat)
	face.queue_redraw()
	var so_far := clampf(all_drunk() - r.from, 0.0, r.litres)
	var bar: Control = r.row.get_node("Foot/Bar")
	bar.set_meta("full", so_far / r.litres)
	bar.get_node("Litres").text = game.fmt_of(so_far, r.litres)
	bar.queue_redraw()


# --- What runs


func start(action: String, called: String, left: float, good: bool) -> void:
	if running.has(action):
		running[action].whole = maxf(running[action].whole, left)
		running[action].left = left
		return
	var line: Control
	if action == "drink_or_lose":
		line = big_clock(called)
		big = line
	else:
		line = row(action, called, good)
		rows.add_child(line)
	running[action] = {"left": left, "whole": left, "name": called, "row": line, "good": good}
	if action == "thin_straw":
		own_tool = game.tool
		set_saves()
		game.tool = 0
	elif action == "blackout":
		fog = black_fog()
		cam.add_child(fog)
	elif action == "freeze" or action == "reverse_controls":
		set_controls()


func end(action: String, saved := false) -> void:
	var r: Dictionary = running[action]
	running.erase(action)
	if action == "drink_or_lose" and saved:
		# The clock stops, green, for a moment
		var face: Control = r.row.get_node("Face")
		face.set_meta("saved", true)
		r.row.get_node("Foot/Stake").get_theme_stylebox("panel").bg_color = HELP
		face.scale = Vector2.ONE
		face.queue_redraw()
		var tween: Tween = r.row.create_tween()
		tween.tween_interval(1.0)
		tween.tween_property(r.row, "modulate:a", 0.0, 0.3)
		tween.tween_callback(r.row.queue_free)
	else:
		r.row.queue_free()
	if r.has("guests"):
		for guest in r.guests:
			send_home(guest)
	elif action == "thin_straw":
		if not lent_back:
			game.tool = own_tool
		own_tool = -1
		lent_back = false
		set_saves()
	elif action == "blackout" and is_instance_valid(fog):
		fog.queue_free()
	elif action == "freeze" or action == "reverse_controls":
		set_controls()


const MOVES := ["move_forward", "move_back", "move_left", "move_right", "jump"]
const LOOKS := ["look_left", "look_right", "look_up", "look_down", "drink", "interact", "swap", "recall", "sprint"]


## Has the game's controls as what runs wants them: all the player's own keys, but the ones taken off or swapped.
func set_controls() -> void:
	for action in held:
		InputMap.action_erase_events(action)
		for event in held[action]:
			InputMap.action_add_event(action, event)
	held.clear()
	var off := []
	if running.has("freeze") or is_instance_valid(film):
		off.append_array(MOVES)
	if is_instance_valid(film):
		off.append_array(LOOKS)
	for action in MOVES + LOOKS:
		if action in off or (running.has("reverse_controls") and action in MOVES):
			held[action] = InputMap.action_get_events(action)
	if running.has("reverse_controls"):
		for pair in [["move_forward", "move_back"], ["move_left", "move_right"]]:
			for i in 2:
				InputMap.action_erase_events(pair[i])
				for event in held[pair[1 - i]]:
					InputMap.action_add_event(pair[i], event)
	for action in off:
		InputMap.action_erase_events(action)
		Input.action_release(action)


func _process(dt: float) -> void:
	if not there():
		if built:
			lose()
		if not find():
			return
	keep_off_leaderboards()
	if game.drunk < drunk_was * 0.5:
		# They started over, where only waves take from it: what still runs goes by the litres of the last run, and so did
		# the straw they had
		if own_tool >= 0:
			own_tool = game.tool
		clear()
		given_back = 0.0
	drunk_was = game.drunk
	if game.finished and (not waves.is_empty() or running.keys().any(needs_sea)):
		# The last sip: nothing of ours is in the way of the ending
		clear()
	# In a menu everything waits, and none of it is in the way. With the shop open the game goes on, and so do its own
	# boosts and the dare, or the player could sit it out there while their helpers drink. The rest waits for them
	var paused := get_tree().paused
	var shopping: bool = not paused and not player.input_enabled
	layer.visible = not paused
	if own_tool >= 0 and lent_back == playing():
		lent_back = not lent_back
		if lent_back:
			game.tool = own_tool
		else:
			# It may be another by now: one they bought, or another save's
			own_tool = game.tool
		set_saves()
	if paused:
		return
	if not shopping:
		clock += dt
		krakens(dt)
	for action in running.keys():
		if shopping and action != "drink_or_lose" and not BOOSTS.has(action):
			continue
		var r: Dictionary = running[action]
		if BOOSTS.has(action):
			var id: String = GAMES_NAME[action]
			r.left = float(game.boosts.get(id, 0.0))
			# Ours says it already
			var chip = ui._boost_chips.get(id)
			for part in (chip if chip is Array else [chip]):
				if part is HBoxContainer:
					part.visible = false
		elif r.has("guests"):
			r.left = 0.0
			for guest in r.guests.duplicate():
				guest.left -= dt
				r.left = maxf(r.left, guest.left)
				if guest.left <= 0.0:
					r.guests.erase(guest)
					send_home(guest)
		else:
			r.left -= dt
		if action == "drink_or_lose":
			tick_clock(r)
			if all_drunk() - r.from >= r.litres:
				end(action, true)
				ui._sfx_stinger.play()
			elif r.left <= 0.0:
				end(action)
				sea_wins(r.share)
			continue
		if r.left <= 0.0:
			end(action)
			continue
		var many := 1
		if action == "kraken":
			many = beasts.filter(func(beast): return beast.here()).size()
		elif r.has("guests"):
			many = r.guests.size()
		r.row.get_node("Text").text = "%s%s %d s" % [r.name, " ×%d" % many if many > 1 else "", ceili(r.left)]
		r.row.get_node("Badge").queue_redraw()
	if shopping:
		return
	for r in running.values():
		for guest in r.get("guests", []):
			tend(guest)
			if guest.out:
				take(guest.thirst * dt * (3.0 if game.boost_on("crew3") else 1.0))
	film_next()
	if sea > 0.0:
		pour(dt)
	if tide_left > 0.0:
		tide_left = maxf(tide_left - dt, 0.0)
		var height: float = world.water_y + tide * sin(PI * tide_left / SWING)
		world.water.position.y = height
		# The sand is wet, and green, under the height it knows
		world._terrain_mat.set_shader_parameter("water_y", height)
	if own_tool >= 0:
		game.tool = 0
	# The messages go below the clock
	var top := 100.0 + (big.size.y + 14.0 if is_instance_valid(big) else 0.0)
	messages.offset_top = lerpf(messages.offset_top, top, 1.0 - exp(-14.0 * dt))
	turn(dt)
	view()


## The next of the water viewers take. It pays the player its normal price, as what helpers take.
func pour(dt: float) -> void:
	var some := minf(sea, sea_speed * dt)
	take(some)
	sea -= some


## Takes water out of the sea, all but the last sip, which is the player's.
func take(litres: float) -> void:
	litres = minf(litres, game.water_left() - game.avg_sip())
	if litres > 0.0 and not game.finished:
		game._take_water(litres)


## The litres of the goal the player sees.
func goal_litres() -> float:
	var goals: Array = game.GOALS
	return goals[mini(game.goal, goals.size() - 1)].l


# --- The krakens


func set_stage() -> void:
	if not is_instance_valid(stage):
		stage = Node3D.new()
		world.add_child(stage)


## "" when it comes, else why not.
func call_kraken(beast: Beast) -> String:
	set_stage()
	if not is_instance_valid(beast.eye):
		# The game has one much later on, far out, which only looks. Its arms are there, hidden
		if not ResourceLoader.exists(EYE):
			return "failed: This version of the game has no kraken."
		var eye: Node3D = load(EYE).new()
		for part in EYE_NEEDS:
			if not (part in eye or eye.has_method(part)):
				eye.free()
				return "failed: This version of the game has no kraken_eye.%s." % part
		eye.world = world
		eye.player = player
		eye.auto = false
		world.add_child(eye)
		beast.eye = eye
	if not beasts.any(func(other): return other.here()):
		kraken_at = atan2(player.global_position.z, player.global_position.x)
	beast.since = 0.0
	beast.out = false
	beast.slam = -1.0
	beast.acts = KRAKEN_SHOW.duplicate()
	beast.act_in = KRAKEN_COMES
	var place: Array = KRAKEN_PLACES[beasts.find(beast)]
	var spot := in_bay(kraken_at + place[0], KRAKEN_FAR + place[1], KRAKEN_WIDE * KRAKEN_SIZE, place[2])
	var room := shore(atan2(spot.z, spot.x)) - TEMPLE
	beast.size = clampf(room / KRAKEN_WIDE / 2.0, KRAKEN_LEAST, KRAKEN_SIZE)
	var model: Node3D = beast.eye._root.get_node("kraken")
	model.scale = Vector3.ONE * beast.size
	model.position.y = -3.1 * beast.size
	# What its surface_at does, which wants 12 metres of water: near the end of the game no place is that deep
	beast.eye._root.global_position = spot + Vector3.DOWN * 48.0
	beast.eye._root.visible = true
	beast.eye._state = 1
	beast.eye._t = 0.0
	beast.eye._stay = 60.0
	beast.eye._looked = 0.0
	beast.eye._face(1.0, 0.0)
	beast.eye._groan(0.55, 2.0)
	watched = beast
	roll_film()
	return ""


## Their frame: the weather, the ink, the camera, and each one's own.
func krakens(dt: float) -> void:
	shake = maxf(shake - dt, 0.0)
	var stormy := 1.0 if beasts.any(func(beast): return beast.up()) else 0.0
	for wave in waves:
		if wave.wall != null:
			stormy = maxf(stormy, wave.size)
	if running.has("drink_or_lose"):
		stormy = maxf(stormy, 1.0 - running.drink_or_lose.left / DARE_STORM)
	weather(stormy, dt)
	move_waves(dt)
	if ink_left > 0.0:
		# It's in the player's eyes: another kraken's take doesn't show it, and it waits until they're back
		ink.visible = not is_instance_valid(film)
		if ink.visible:
			ink_left -= dt
		else:
			ink.set_meta("born", float(ink.get_meta("born")) + dt)
		ink.material.set_shader_parameter("age", clock - float(ink.get_meta("born")))
		ink.material.set_shader_parameter("left", ink_left)
		ink.material.set_shader_parameter("ratio", ink.size.x / maxf(ink.size.y, 1.0))
		if ink_left <= 0.0:
			ink.queue_free()
	for beast in beasts:
		if beast.here():
			visit(beast, dt)
	if is_instance_valid(film):
		# After a frame that took long, the film goes on from where it was: catching up would be a jump
		if film_guests:
			shoot_guests(minf(dt, 0.05))
		else:
			shoot(minf(dt, 0.05))


# --- The take of a kraken that comes


## The film of a kraken that comes: it takes over from the player's eyes, or goes on from what was on film.
func roll_film() -> void:
	open_film()
	film_guests = false
	showing.clear()
	film_side = clear_side()


## The film camera takes over from the player's eyes. Nothing the player does moves it.
func open_film() -> void:
	film_back = 0.0
	if is_instance_valid(film):
		return
	film = Camera3D.new()
	film.near = cam.near
	film.far = cam.far
	world.add_child(film)
	film.global_transform = cam.global_transform
	film_at.now = cam.global_position
	film_aim.now = cam.global_position - cam.global_basis.z * 60.0
	film_wide.now = Vector3(cam.fov, 0.0, 0.0)
	film_lift.now = Vector3.ZERO
	for glide in [film_at, film_aim, film_wide, film_lift]:
		glide.speed = Vector3.ZERO
	film.fov = cam.fov
	film.make_current()
	player.set_process_unhandled_input(false)
	set_controls()
	for top in [true, false]:
		var bar := ColorRect.new()
		bar.color = Color.BLACK
		bar.mouse_filter = Control.MOUSE_FILTER_IGNORE
		bar.set_anchors_preset(Control.PRESET_TOP_WIDE if top else Control.PRESET_BOTTOM_WIDE)
		layer.add_child(bar)
		layer.move_child(bar, 0)
		bars.append(bar)


## Shows the lent helpers that came, when there's nothing bigger going on and the player had some time to play.
func film_next() -> void:
	if not is_instance_valid(film):
		var busy := running.has("drink_or_lose") or beasts.any(func(beast): return beast.here())
		if busy:
			showing.clear()
		if showing.is_empty() or clock < shown_at + SHOW_GAP:
			return
		open_film()
		film_guests = true
		way_time = 0.0
	showing = showing.slice(-SHOW_MOST)


## Goes to each of them, then back to the player's eyes. Every way starts and ends softly, and takes longer the more it
## turns.
func shoot_guests(dt: float) -> void:
	while not showing.is_empty() and not is_instance_valid(showing[0].node):
		showing.pop_front()
		way_time = 0.0
	var at := cam.global_position
	var look := cam.global_rotation
	var wide := cam.fov
	if not showing.is_empty():
		var shown: Array = SHOWN[HELPERS[showing[0].which]]
		var size: float = shown[0]
		# A bit over its middle, so its viewer's name has room under the messages
		var aim: Vector3 = showing[0].node.global_position + Vector3.UP * (shown[1] + size * 0.35)
		var far := size * 3.0 + 2.5
		if size < 5.0:
			# From the sea, which they look at, and a bit from the side: the next one along the beach would be in the way
			var inward := Vector3(-aim.x, 0.0, -aim.z).normalized()
			var along := inward.cross(Vector3.UP)
			if along.dot(at - aim) < 0.0:
				along = -along
			at = aim + (along * 0.5 + inward * 0.85).normalized() * far + Vector3.UP * (size * 0.5 + 0.4)
		else:
			# Toward the ones far out, and closer with the lens
			at += (aim - at).normalized() * clampf(at.distance_to(aim) - far, 0.0, 25.0) + Vector3.UP * 2.0
		at.y = maxf(at.y, maxf(world.ground_y(at.x, at.z), world.water_y) + 1.2)
		var ahead := aim - at
		look = Vector3(atan2(ahead.y, Vector2(ahead.x, ahead.z).length()), atan2(-ahead.x, -ahead.z), 0.0)
		wide = clampf(rad_to_deg(2.0 * atan(size * 2.0 / ahead.length())), 8.0, 66.0)
	if way_time == 0.0:
		way_at = film_at.now
		way_look = film.global_rotation
		way_wide = film.fov
		way_since = 0.0
		var turns := Basis.from_euler(way_look).z.angle_to(Basis.from_euler(look).z)
		way_time = clampf(rad_to_deg(turns) / SHOW_TURN, SHOW_WAY[0], SHOW_WAY[1])
		if not showing.is_empty():
			# It pops up as the camera gets there
			showing[0].pop = minf(showing[0].pop, clock + way_time - 0.35)
	way_since += dt
	var k := clampf(way_since / way_time, 0.0, 1.0)
	k = k * k * k * (k * (6.0 * k - 15.0) + 10.0)
	film_at.now = way_at.lerp(at, k)
	film_lift.to(Vector3.UP * over_waves(film_at.now), 0.6, dt)
	film.global_position = film_at.now + film_lift.now
	film.global_rotation = Vector3(
		lerpf(way_look.x, look.x, k), lerp_angle(way_look.y, look.y, k), lerp_angle(way_look.z, look.z, k)
	)
	film.fov = lerpf(way_wide, wide, k)
	if not showing.is_empty():
		dress(minf(1.0, 1.0 - ui.hud.modulate.a + dt * 3.0))
		if way_since > way_time + SHOW_STAY:
			showing.pop_front()
			way_time = 0.0
	else:
		dress(1.0 - smoothstep(0.55, 1.0, k))
		if way_since >= way_time:
			cut_film()


## The end of a kraken's film, back into the player's eyes, and what the screen shows meanwhile.
func expose(on: float) -> void:
	if film_back > 0.0:
		var k := smoothstep(0.0, 1.0, film_back)
		film.global_transform = film.global_transform.interpolate_with(cam.global_transform, k)
		film.fov = lerpf(film.fov, cam.fov, k)
		on = 1.0 - k
	dress(on)
	if film_back >= 1.0:
		cut_film()


## The bars of a film, and nothing of the game's own display.
func dress(on: float) -> void:
	ui.hud.modulate.a = 1.0 - on
	cam.get_node("Straw").visible = false
	var tall: float = get_viewport().get_visible_rect().size.y * 0.105 * on
	bars[0].offset_bottom = tall
	bars[1].offset_top = -tall


## Where the camera of a shot stands: around the player, or out over the water, past the signs of the beach.
func stand(shot: Dictionary, side: float) -> Vector3:
	var eyes := cam.global_position
	var where := atan2(eyes.z, eyes.x)
	var inland := Vector2(eyes.x, eyes.z).length() - shore(where)
	if inland > 40.0:
		# Late in the game the water can be 200 metres from them: the film is set closer to it, and flies there over the
		# corals of the old seabed
		eyes = on_beach(where, 40.0, 0.0) + Vector3.UP * (1.7 + minf(0.1 * (inland - 40.0), 10.0))
	var to: Vector3 = watched.eye._root.global_position
	var ahead := Vector3(to.x - eyes.x, 0.0, to.z - eyes.z).normalized()
	var aside := ahead.cross(Vector3.UP) * float(shot.aside) * side
	if shot.has("shore"):
		var out := minf(maxf(shot.shore, 8.0 - inland), (shore(where) - TEMPLE) / 2.0)
		return in_bay(where, out, 0.0) + Vector3.UP * float(shot.up) + aside
	var at := eyes + ahead * float(shot.ahead) + aside + Vector3.UP * float(shot.up)
	at.y = maxf(at.y, maxf(world.ground_y(at.x, at.z), world.water_y) + 1.8)
	# On the player's side of a wall
	var way := PhysicsRayQueryParameters3D.create(eyes, at)
	var themselves: Array[RID] = [player.get_rid()]
	way.exclude = themselves
	var hit := world.get_world_3d().direct_space_state.intersect_ray(way)
	return eyes.lerp(hit.position, 0.9) if hit else at


## How much higher the camera has to be there to ride over the waves: inside one, all it sees is foam.
func over_waves(at: Vector3) -> float:
	var lift := 0.0
	for wave in waves:
		if is_instance_valid(wave.wall):
			var way := at - wave.from
			var gap := Vector2(way.x, way.z).length() - wave.far
			var near := smoothstep(80.0, 25.0, gap) * smoothstep(-46.0, -8.0, gap)
			lift = maxf(lift, (world.water_y + wave.tall + 4.0 - at.y) * near)
	return lift


## The side the camera films it from, 1 for the right: where the others' arms hide less of it.
func clear_side() -> float:
	var best := 1.0
	var most := -1.0
	var root: Node3D = watched.eye._root
	var to := Vector2(root.global_position.x, root.global_position.z)
	for side: float in [1.0, -1.0]:
		var from := stand(TAKE[1], side)
		var free := INF
		for other in beasts:
			if other == watched or not other.here():
				continue
			for i in 8:
				var foot := arm_foot(other, i)
				var arm := Vector2(foot.x, foot.z)
				free = minf(free, Geometry2D.get_closest_point_to_segment(arm, Vector2(from.x, from.z), to).distance_to(arm))
		if free > most:
			most = free
			best = side
	return best


func cut_film() -> void:
	if not is_instance_valid(film):
		return
	cam.make_current()
	film.queue_free()
	film = null
	if film_guests:
		film_guests = false
		shown_at = clock
	player.set_process_unhandled_input(true)
	cam.get_node("Straw").visible = true
	ui.hud.modulate.a = 1.0
	for bar in bars:
		bar.queue_free()
	bars.clear()
	set_controls()


func shoot(dt: float) -> void:
	var root: Node3D = watched.eye._root
	var kraken := Vector3(root.global_position.x, world.water_y, root.global_position.z)
	var eyes := cam.global_position
	var ahead := Vector3(kraken.x - eyes.x, 0.0, kraken.z - eyes.z).normalized()
	# Back in their eyes, the player looks at it
	player.yaw = atan2(-ahead.x, -ahead.z)
	player.pitch = 0.06
	var shot: Dictionary = TAKE[0]
	for next in TAKE:
		if watched.since >= next.from:
			shot = next
	film_at.to(stand(shot, film_side), 1.5, dt)
	film_aim.to(kraken + Vector3.UP * shot.aim * watched.size / KRAKEN_SIZE, 1.1, dt)
	film_wide.to(Vector3(shot.wide, 0.0, 0.0), 1.3, dt)
	# A hand that holds it, and more when the ground shakes
	var hand := 0.10 + 0.55 * minf(shake, 1.5)
	var sway := hand * Vector3(
		sin(clock * 1.9) + 0.5 * sin(clock * 11.0) * shake, sin(clock * 2.3 + 1.0) + 0.6 * sin(clock * 13.7) * shake, 0.0
	)
	var lift := over_waves(film_at.now)
	film_lift.to(Vector3.UP * lift, 0.6 if lift > film_lift.now.y else 1.3, dt)
	film.global_position = film_at.now + film_lift.now
	film.look_at(film_aim.now + sway, Vector3.UP)
	film.rotate_object_local(Vector3.BACK, 0.012 * sin(clock * 0.8) + 0.010 * shake * sin(clock * 12.0))
	film.fov = film_wide.now.x
	if watched.since > TAKE_ENDS or not watched.here():
		film_back += dt / TAKE_BACK
	expose(maxf(smoothstep(0.0, 0.8, watched.since), 1.0 - ui.hud.modulate.a))


## One kraken's frame: its head, its arms, its wall of water, and the next of what it does.
func visit(beast: Beast, dt: float) -> void:
	beast.since += dt
	var root: Node3D = beast.eye._root
	if beast.up() and not beast.out and root.global_position.y + 2.2 * beast.size > world.water_y:
		# Its head breaks the surface: the first wall of water leaves with it
		beast.out = true
		beast.eye._groan(0.75, 6.0)
		shake = 2.2
		flashes = [clock, clock + 0.2]
		splash_at(Vector3(root.global_position.x, world.water_y, root.global_position.z), 2.8)
		kraken_wave(beast, 0)
	move_arms(beast, dt)
	if not beast.up():
		return
	# Looked at, the game's dives
	beast.eye._looked = 0.0
	beast.eye._stay = 60.0
	if beast.since < ARMS_AT:
		shake = maxf(shake, 0.2 + 0.06 * beast.since)
	beast.act_in -= dt
	if beast.act_in > 0.0:
		return
	if beast.acts.is_empty():
		beast.eye._stay = 0.0
		return
	var act: Array = beast.acts.pop_front()
	beast.act_in = act[1]
	var head: Vector3 = root.global_position + Vector3.UP * 1.4 * beast.size
	match act[0]:
		"slam":
			beast.eye._groan(0.9, 4.0)
			beast.slam = 0.0
		"ink":
			beast.eye._groan(1.5, 0.0)
			spit_ink(head)
		"blow":
			beast.eye._groan(1.1, 2.0)
			fountain(head + Vector3.UP * 8.0)
			tide = SWELL
			tide_left = SWING
		"heist":
			beast.eye._groan(1.3, 0.0)
			if game.wallet > 0.0:
				var wallet: Control = ui.wallet_big
				spray_coins(wallet.global_position + wallet.size / 2.0)
				coins_to(head)
				money(-game.wallet * KRAKEN_MONEY / 100.0)


## A darker sky and a sea that heaves, while one is there. All of it is the game's own again after.
func weather(stormy: float, dt: float) -> void:
	storm = move_toward(storm, stormy, dt / 2.6)
	if storm == 0.0 and light.is_empty():
		return
	var sky: Environment = get_node("/root/Main/WorldEnvironment").environment
	var sun: DirectionalLight3D = get_node("/root/Main/Sun")
	var water: ShaderMaterial = world.water.get_active_material(0)
	if light.is_empty():
		light = {"bright": sky.adjustment_brightness, "color": sky.adjustment_saturation, "sun": sun.light_energy}
	# Lightning, as one breaks the surface and as its arms come down
	var flash := 0.75 if flashes.any(func(at): return clock >= at and clock < at + 0.09) else 0.0
	sky.adjustment_brightness = light.bright * lerpf(1.0, 0.83, storm) + flash
	sky.adjustment_saturation = light.color * lerpf(1.0, 0.92, storm)
	sun.light_energy = light.sun * lerpf(1.0, 0.62, storm)
	water.set_shader_parameter("wave_height", lerpf(0.45, 3.4, storm))
	water.set_shader_parameter("calm_keep", lerpf(0.12, 0.45, storm))
	water.set_shader_parameter("foam_width", lerpf(0.45, 1.1, storm))
	if storm == 0.0:
		for changed in ["wave_height", "foam_width"]:
			water.set_shader_parameter(changed, null)
		water.set_shader_parameter("calm_keep", 0.12)
		light.clear()


## Where one of its eight arms comes out of the water.
func arm_foot(beast: Beast, i: int) -> Vector3:
	var model: Node3D = beast.eye._root.get_node("kraken")
	var tip: Vector3 = model.get_node("arm_%d" % i).get_active_material(0).get_shader_parameter("arm_end")
	var foot: Vector3 = model.to_global(Vector3(tip.x, 0.0, tip.z))
	foot.y = world.water_y
	return foot


## Its eight arms: out one after the other, swaying, and down on the water together.
func move_arms(beast: Beast, dt: float) -> void:
	var model: Node3D = beast.eye._root.get_node("kraken")
	var down := 1.0 - clampf(beast.eye._t / 1.6, 0.0, 1.0) if beast.eye._state == 3 else 1.0
	var bend := 0.0
	var landed := false
	if beast.slam >= 0.0:
		landed = beast.slam < 0.93 and beast.slam + dt >= 0.93
		beast.slam += dt
		# Up, down hard, and back
		if beast.slam < 0.7:
			bend = 0.15 * sin(beast.slam / 0.7 * PI / 2.0)
		elif beast.slam < 0.95:
			bend = lerpf(0.15, -0.17, (beast.slam - 0.7) / 0.25)
		elif beast.slam < 2.0:
			bend = lerpf(-0.17, 0.0, (beast.slam - 0.95) / 1.05)
		else:
			beast.slam = -1.0
	if landed:
		shake = 2.4
		flashes = [clock]
		kraken_wave(beast, 1)
	for i in 8:
		var arm: MeshInstance3D = model.get_node("arm_%d" % i)
		var skin: ShaderMaterial = arm.get_active_material(0)
		if not arm.has_meta("theta"):
			arm.set_meta("theta", float(skin.get_shader_parameter("arm_theta")))
			arm.set_meta("phase", float(skin.get_shader_parameter("arm_phase")))
		var since := beast.since - ARMS_AT - i * ARMS_PACE
		var out := clampf(since / 0.8, 0.0, 1.0)
		# Past its height and back
		out = (1.0 + 2.2 * pow(out - 1.0, 3.0) + 1.2 * pow(out - 1.0, 2.0)) * down if out > 0.0 else 0.0
		arm.visible = out > 0.0
		var tip: Vector3 = skin.get_shader_parameter("arm_end")
		var side := Vector3(tip.x, 0.0, tip.z).normalized().cross(Vector3.UP).normalized()
		arm.transform = Transform3D(Basis(side, bend + 0.02 * sin(clock * 1.3 + i)), Vector3(0.0, lerpf(-4.6, 0.0, out), 0.0))
		skin.set_shader_parameter("arm_phase", float(arm.get_meta("phase")) + clock * 1.2)
		skin.set_shader_parameter("arm_theta", float(arm.get_meta("theta")) * (0.84 + 0.16 * sin(clock * 0.9 + i * 1.7)))
		var foot := arm_foot(beast, i)
		if since >= 0.0 and since - dt < 0.0 and beast.up():
			splash_at(foot, 1.0)
			shake = maxf(shake, 0.7)
		if landed:
			splash_at(foot, 1.5)


## Water thrown up where something big breaks the surface: a crown of it, drops, and a ring of foam running out.
func splash_at(at: Vector3, big: float) -> void:
	var crown := water_wall(TAU, 7.0 * big)
	crown.global_position = at
	crown.rotation.y = randf() * TAU
	var paint: ShaderMaterial = crown.get_meta("paint")
	crown.create_tween().tween_method(func(k: float):
		paint.set_shader_parameter("far", lerpf(3.5, 11.0, 1.0 - pow(1.0 - k, 2.0)) * big)
		paint.set_shader_parameter("tall", 10.0 * big * sin(PI * pow(k, 0.7)))
	, 0.0, 1.0, 1.25)
	later(crown, 1.3)
	var drops := CPUParticles3D.new()
	drops.one_shot = true
	drops.explosiveness = 0.9
	drops.amount = 44 if big < 2.0 else 90
	drops.lifetime = 1.7
	drops.mesh = drop_mesh(Color(0.88, 0.98, 1.0, 0.92))
	drops.particle_flag_align_y = true
	drops.emission_shape = CPUParticles3D.EMISSION_SHAPE_SPHERE
	drops.emission_sphere_radius = 4.0 * big
	drops.direction = Vector3.UP
	drops.spread = 34.0
	drops.initial_velocity_min = 13.0 * sqrt(big)
	drops.initial_velocity_max = 31.0 * sqrt(big)
	drops.gravity = Vector3(0.0, -30.0, 0.0)
	drops.scale_amount_min = 0.2 * big
	drops.scale_amount_max = 0.7 * big
	stage.add_child(drops)
	drops.global_position = at
	drops.emitting = true
	later(drops, 2.2)
	var ring := MeshInstance3D.new()
	var round := TorusMesh.new()
	round.inner_radius = 0.86
	round.outer_radius = 1.0
	round.rings = 40
	round.ring_segments = 4
	var foam := StandardMaterial3D.new()
	foam.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	foam.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	foam.albedo_color = Color(1.0, 1.0, 1.0, 0.9)
	round.material = foam
	ring.mesh = round
	stage.add_child(ring)
	ring.global_position = at + Vector3.UP * 0.5
	ring.scale = Vector3(4.0, 1.0, 4.0) * big
	var grow := ring.create_tween().set_parallel()
	var wide := Vector3(21.0 * big, 0.6, 21.0 * big)
	grow.tween_property(ring, "scale", wide, 1.8).set_ease(Tween.EASE_OUT).set_trans(Tween.TRANS_QUAD)
	grow.tween_property(foam, "albedo_color:a", 0.0, 1.8)
	later(ring, 1.9)
	boom(at, 0.62 / sqrt(big), 3.0 * big)


## The game's own splash, deeper and louder for something this big.
func boom(at: Vector3, pitch: float, db: float) -> void:
	var sound := AudioStreamPlayer3D.new()
	sound.stream = player.WATER_JUMP_SOUND
	sound.bus = player.sfx_pour.bus
	sound.unit_size = 60.0
	sound.max_distance = 900.0
	sound.pitch_scale = pitch * randf_range(0.9, 1.1)
	sound.volume_db = db
	stage.add_child(sound)
	sound.global_position = at
	sound.play()
	later(sound, 5.0)


## A drop, long the way it flies. See-through, or the game draws its outline around it.
func drop_mesh(color: Color) -> SphereMesh:
	var drop := SphereMesh.new()
	drop.radius = 0.5
	drop.height = 1.9 if color.a < 1.0 else 1.0
	drop.radial_segments = 10
	drop.rings = 5
	var wet := StandardMaterial3D.new()
	wet.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	wet.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA if color.a < 1.0 else BaseMaterial3D.TRANSPARENCY_DISABLED
	wet.albedo_color = color
	drop.material = wet
	return drop


func later(node: Node, seconds: float) -> void:
	var tween := node.create_tween()
	tween.tween_interval(seconds)
	tween.tween_callback(node.queue_free)


func kraken_wave(beast: Beast, part: int) -> void:
	send_wave(beast.eye._root.global_position, KRAKEN_WATER / 100.0, part, 2)


func send_wave(from: Vector3, share: float, part: int, parts: int, wait := 0.0, coins := false) -> void:
	var wave := Wave.new()
	wave.from = from
	# To the beach the player is at
	var to := on_beach(atan2(player.global_position.z, player.global_position.x), 3.0, 0.0) - from
	wave.reach = Vector2(to.x, to.z).length()
	wave.share = share
	wave.part = part
	wave.parts = parts
	wave.wait = wait
	wave.coins = coins
	waves.append(wave)


## Standing water in an arc of so many radians, as thick as `wide`: steep outside, foam on its crest and its foot.
## Its material, under "paint", has how far out it stands (far) and how high (tall).
func water_wall(spread: float, wide: float) -> MeshInstance3D:
	var closed := spread > 6.0
	var sheet := PlaneMesh.new()
	sheet.size = Vector2.ONE
	sheet.subdivide_width = 56 if closed else 120
	sheet.subdivide_depth = 8 if closed else 12
	var shader := Shader.new()
	shader.code = """
shader_type spatial;
render_mode unshaded, cull_disabled, shadows_disabled;
uniform float far = 1.0;
uniform float tall = 0.0;
uniform float spread = 2.3;
uniform float wide = 30.0;
uniform float closed = 0.0;
uniform float seed = 0.0;
varying float rise;
varying vec2 at;
float wobble(float x) {
	return 0.42 * sin(x * 0.61 + seed) + 0.33 * sin(x * 1.37 + 1.9 * seed) + 0.25 * sin(x * 2.91 + TIME * 1.4);
}
void vertex() {
	float side = UV.x * 2.0 - 1.0;
	float turn = side * spread * 0.5;
	float s = UV.y;
	float body = smoothstep(0.0, 0.72, s) * (1.0 - smoothstep(0.84, 1.0, s));
	float ends = max(closed, 1.0 - smoothstep(0.5, 1.0, abs(side)));
	float k = closed > 0.5 ? 1.0 : 6.0;
	float bumps = 0.84 + 0.16 * sin(turn * 5.0 * k + TIME * 2.6 + seed) * sin(turn * 3.0 * k - TIME * 1.9);
	rise = body * ends;
	float out_to = far + (s - 0.84) * wide + body * body * tall * 0.7;
	VERTEX = vec3(cos(turn) * out_to, tall * rise * bumps, sin(turn) * out_to);
	at = vec2(turn * (closed > 0.5 ? 9.0 : 62.0), s);
}
vec3 paint(vec3 c) { return pow(c, vec3(2.2)); }
void fragment() {
	float w = wobble(at.x);
	float streak = 0.5 + 0.5 * wobble(at.x * 1.7 + 0.8 * sin(at.y * 9.0 + TIME) + 4.0);
	vec3 color = mix(paint(vec3(0.07, 0.42, 0.60)), paint(vec3(0.27, 0.84, 0.84)), smoothstep(0.1, 0.85, rise));
	color = mix(color, paint(vec3(0.58, 0.95, 0.95)), smoothstep(0.70, 0.74, streak) * smoothstep(0.25, 0.5, rise) * 0.55);
	float foam = step(0.84, rise + w * 0.09) + step(0.955, at.y + w * 0.028);
	ALBEDO = mix(color, vec3(1.0), clamp(foam, 0.0, 1.0));
	ALPHA = smoothstep(0.015, 0.1, rise) * smoothstep(0.0, 0.6, tall);
}
"""
	var material := ShaderMaterial.new()
	material.shader = shader
	material.set_shader_parameter("spread", spread)
	material.set_shader_parameter("wide", wide)
	material.set_shader_parameter("closed", 1.0 if closed else 0.0)
	material.set_shader_parameter("seed", randf() * 40.0)
	sheet.material = material
	var water := MeshInstance3D.new()
	water.mesh = sheet
	water.extra_cull_margin = 400.0
	water.set_meta("paint", material)
	stage.add_child(water)
	return water


func move_waves(dt: float) -> void:
	for wave: Wave in waves.duplicate():
		wave.wait -= dt
		if wave.wait > 0.0:
			continue
		if wave.wall == null:
			if wave.parts == 1:
				wave.size = clampf(0.5 + 2.0 * wave.share, 0.5, 1.0)
			set_stage()
			wave.wall = water_wall(2.3, 30.0)
			wave.wall.global_position = Vector3(wave.from.x, world.water_y - 0.2, wave.from.z)
			var to := player.global_position - wave.from
			wave.wall.rotation = Vector3(0.0, -atan2(to.z, to.x), 0.0)
			boom(wave.wall.global_position, 0.3, 9.0)
		var left := wave.reach + 24.0 - wave.far
		var step := minf(WAVE_SPEED * dt, left)
		# How much of the way, all its waves', is behind it, and what that leaves of what's there now: others take theirs too
		var was := (wave.part + (wave.far - 24.0) / wave.reach) / wave.parts
		var now := was + step / wave.reach / wave.parts
		var keeps := (1.0 - wave.share * now) / (1.0 - wave.share * was)
		wave.far += step
		if not game.finished:
			var back: float = game.drunk * (1.0 - keeps)
			game.drunk -= back
			drunk_was = game.drunk
			given_back += back
		if wave.coins and game.wallet > 0.0:
			game._change_wallet(-game.wallet * (1.0 - keeps))
		# It grows on its way, and breaks on the beach
		var breaks := 1.0 - smoothstep(wave.reach, wave.reach + 24.0, wave.far)
		wave.tall = lerpf(3.0, 9.5, smoothstep(24.0, wave.reach - 12.0, wave.far)) * breaks * wave.size
		var paint: ShaderMaterial = wave.wall.get_meta("paint")
		paint.set_shader_parameter("far", wave.far)
		paint.set_shader_parameter("tall", wave.tall)
		# See-through things are drawn in no order of their own: one farther out goes behind, also behind the splashes
		paint.render_priority = int((wave.far - 90.0) / 4.0)
		var away := player.global_position - wave.from
		# As its foot reaches them: from inside it, all they would see is foam
		if not wave.hit and wave.far > Vector2(away.x, away.z).length() - 9.0:
			wave.hit = true
			shake = maxf(shake, 1.4)
			tide = 1.8
			tide_left = SWING
			throw_inland(wave.size)
			soak()
			boom(player.global_position, 0.45, 6.0)
		if step == left:
			wave.wall.queue_free()
			waves.erase(wave)


func throw_inland(size: float) -> void:
	var at := atan2(player.global_position.z, player.global_position.x)
	throw((Vector3(cos(at), 0.0, sin(at)) * WAVE_OUT + Vector3.UP * WAVE_UP) * size)
	carry.x = cos(at) * WAVE_CARRY * size
	carry.z = sin(at) * WAVE_CARRY * size


## Sends the player flying: off the ground first, or it would hold them.
func throw(speed: Vector3) -> void:
	player.global_position.y += 0.15
	player.velocity = speed
	speed_was = speed


## Water over the screen for a moment, as the wave hits.
func soak() -> void:
	var sheet := ColorRect.new()
	sheet.color = Color(0.72, 0.95, 1.0, 0.85)
	sheet.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	sheet.mouse_filter = Control.MOUSE_FILTER_IGNORE
	layer.add_child(sheet)
	layer.move_child(sheet, 0)
	sheet.create_tween().tween_property(sheet, "color:a", 0.0, 0.9).set_ease(Tween.EASE_OUT)
	later(sheet, 1.0)


## A glob of ink from its face to the player's, and then the ink is on the screen.
func spit_ink(from: Vector3) -> void:
	var glob := MeshInstance3D.new()
	var ball := drop_mesh(Color(0.05, 0.03, 0.09))
	ball.radial_segments = 28
	ball.rings = 14
	glob.mesh = ball
	stage.add_child(glob)
	var fly := glob.create_tween()
	fly.tween_method(func(k: float):
		var to := cam.global_position - cam.global_basis.z * 1.2
		glob.global_position = from.lerp(to, k) + Vector3.UP * 14.0 * sin(PI * k)
		glob.scale = Vector3.ONE * lerpf(9.0, 1.6, k) * Vector3(1.0, 1.0 + 0.15 * sin(k * 30.0), 1.0)
	, 0.0, 1.0, 0.75)
	fly.tween_callback(func():
		# Another's goes on top of the first
		if ink_left <= 0.0:
			ink = splash()
			layer.add_child(ink)
			layer.move_child(ink, 0)
		ink_left = KRAKEN_INK
		shake = maxf(shake, 0.4))
	later(glob, 0.8)


## It blows the water back out.
func fountain(from: Vector3) -> void:
	var jet := CPUParticles3D.new()
	jet.amount = 220
	jet.lifetime = 2.6
	jet.mesh = drop_mesh(Color(0.84, 0.97, 1.0, 0.92))
	jet.particle_flag_align_y = true
	jet.emission_shape = CPUParticles3D.EMISSION_SHAPE_SPHERE
	jet.emission_sphere_radius = 2.0
	jet.direction = Vector3.UP
	jet.spread = 15.0
	jet.initial_velocity_min = 34.0
	jet.initial_velocity_max = 48.0
	jet.gravity = Vector3(0.0, -30.0, 0.0)
	jet.scale_amount_min = 0.8
	jet.scale_amount_max = 2.6
	stage.add_child(jet)
	jet.global_position = from
	var tween := jet.create_tween()
	tween.tween_interval(2.4)
	tween.tween_callback(func(): jet.emitting = false)
	later(jet, 5.4)


## Coins from the player over the water, to its face.
func coins_to(to: Vector3) -> void:
	var disc := CylinderMesh.new()
	disc.top_radius = 0.5
	disc.bottom_radius = 0.5
	disc.height = 0.16
	disc.radial_segments = 14
	disc.rings = 1
	var gold := StandardMaterial3D.new()
	gold.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	gold.albedo_color = GOLD
	disc.material = gold
	for i in 18:
		var coin := MeshInstance3D.new()
		coin.mesh = disc
		stage.add_child(coin)
		var from := player.global_position + Vector3(randf_range(-0.6, 0.6), 1.2, randf_range(-0.6, 0.6))
		var over := from.lerp(to, 0.5) + Vector3(randf_range(-9.0, 9.0), randf_range(12.0, 24.0), randf_range(-9.0, 9.0))
		var spin := randf_range(6.0, 14.0)
		coin.global_position = from
		var fly := coin.create_tween()
		fly.tween_interval(i * 0.06)
		fly.tween_method(func(k: float):
			coin.global_position = from.lerp(over, k).lerp(over.lerp(to, k), k)
			coin.rotation = Vector3(k * spin, k * spin * 0.7, 0.0)
			coin.scale = Vector3.ONE * lerpf(0.22, 3.0, k)
		, 0.0, 1.0, 1.35).set_ease(Tween.EASE_IN).set_trans(Tween.TRANS_QUAD)
		fly.tween_callback(coin.queue_free)


## Ink on the screen: splashes that land one after the other and run down, over the game but under our messages.
func splash() -> ColorRect:
	var shader := Shader.new()
	shader.code = """
shader_type canvas_item;
uniform float age;
uniform float left;
uniform float seed;
uniform float ratio = 1.78;
float rnd(float n) { return fract(sin(n * 91.7 + seed) * 43758.5453); }
float bumps(vec2 p) {
	return sin(p.x * 17.0 + seed) * sin(p.y * 13.0 - seed) + 0.5 * sin(p.x * 41.0) * sin(p.y * 37.0 + seed);
}
void fragment() {
	vec2 at = vec2(UV.x * ratio, UV.y);
	float ink = 0.0;
	for (int i = 0; i < 15; i++) {
		float n = float(i);
		// Spread all over, but out of the very middle, where the player looks
		vec2 middle = vec2(fract(n * 0.7549 + rnd(1.0)) * ratio, fract(n * 0.5698 + rnd(2.0)) * 0.95 - 0.05)
			+ (vec2(rnd(n + 11.0), rnd(n + 21.0)) - 0.5) * 0.16;
		vec2 out_of = middle - vec2(0.5 * ratio, 0.5);
		middle += normalize(out_of + 0.001) * max(0.27 - length(out_of), 0.0);
		float landed = age - rnd(n + 61.0) * 0.45;
		float size = mix(0.04, 0.105, rnd(n + 91.0)) * smoothstep(0.0, 0.14, landed);
		float run = (1.0 - exp(-max(landed, 0.0) * 0.35)) * mix(0.06, 0.34, rnd(n + 121.0));
		vec2 off = at - middle;
		// A blot with ragged edges, and the drip that runs out of it
		float turn = atan(off.y, off.x);
		float rough = 1.0 + 0.13 * sin(turn * 3.0 + n * 2.1) + 0.09 * sin(turn * 7.0 + n * 5.3) + bumps(at * 1.7) * 0.06;
		float down = clamp(off.y / max(run, 0.0001), 0.0, 1.0);
		float far = length(off - vec2(0.0, run * down));
		float thin = size * mix(0.36, 0.2, down) + 0.02 * size * smoothstep(0.8, 1.0, down);
		ink += size * size * rough / (dot(off, off) + 0.0004) + thin * thin / (far * far + 0.0004);
	}
	ink *= smoothstep(0.0, 1.6, left);
	float there = smoothstep(0.92, 1.02, ink);
	vec3 color = mix(vec3(0.035, 0.02, 0.07), vec3(0.23, 0.10, 0.36), smoothstep(1.5, 1.0, ink));
	COLOR = vec4(color, there * 0.985);
}
"""
	var material := ShaderMaterial.new()
	material.shader = shader
	material.set_shader_parameter("seed", randf() * 100.0)
	var sheet := ColorRect.new()
	sheet.material = material
	sheet.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	sheet.mouse_filter = Control.MOUSE_FILTER_IGNORE
	sheet.set_meta("born", clock)
	return sheet


# --- Lent helpers


## Which helper an action lends, or -1.
func lent(action: String) -> int:
	return HELPERS.find(action.trim_suffix("_lend")) if action.ends_with("_lend") else -1


## One more of them, for its own time and with its viewer's name over it.
func lend(action: String, called: String, seconds: float, who: String) -> void:
	if not running.has(action):
		var line := row(action, called, true)
		rows.add_child(line)
		running[action] = {"left": seconds, "whole": seconds, "name": called, "row": line, "good": true, "guests": []}
	var r: Dictionary = running[action]
	var guest: Dictionary
	if r.guests.size() < GUESTS:
		guest = bring(lent(action), r.guests.map(func(other): return other.slot))
		guest.left = seconds
		r.guests.append(guest)
	else:
		guest = r.guests.reduce(func(least, other): return other if other.left < least.left else least)
		guest.left += seconds
	guest.tag.text = who
	r.left = maxf(r.left, guest.left)
	r.whole = maxf(r.whole, r.left)
	showing.erase(guest)
	showing.append(guest)
	if is_instance_valid(film) or clock >= shown_at + SHOW_GAP:
		# The camera comes to see it first
		guest.pop = maxf(guest.pop, clock + 9.0) if not guest.out else guest.pop


## A helper of our own, which the game's lists never hear of: it looks up everything on them for good, and a helper
## gone from there took the whole game down. Its loose parts, like the straw, the game hangs on the world.
func bring(which: int, taken: Array) -> Dictionary:
	var before := {}
	for part in world.get_children():
		before[part] = true
	var node: Node3D = helpers._make(which, true)
	var parts := world.get_children().filter(func(part): return not before.has(part))
	if node.get_parent() == null:
		world.add_child(node)
	var tag := Label3D.new()
	tag.font = ui.f_bold
	tag.font_size = 44
	tag.outline_size = 16
	tag.modulate = HELP
	tag.outline_modulate = INK
	tag.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	tag.fixed_size = true
	tag.no_depth_test = true
	tag.pixel_size = 0.0009
	tag.render_priority = 20
	tag.outline_render_priority = 19
	world.add_child(tag)
	# Not until it has its place
	node.visible = false
	tag.visible = false
	var at := atan2(player.global_position.z, player.global_position.x)
	var slot := range(GUESTS).filter(func(free): return not free in taken)[0] as int
	# It drinks of the goal as it is now: the next may be ten times that
	var guest := {
		"which": which, "slot": slot, "node": node, "parts": parts, "tag": tag, "at": at, "aside": 0.0,
		"thirst": goal_litres() * THIRST, "left": 0.0, "scale": node.scale, "pop": clock, "out": false,
	}
	match HELPERS[which]:
		"crab", "pelican", "camel", "robot":
			guest.aside = free_side(at, 2.2, sides(at, 4.0, 4.0), 0.9)
		"pump", "vacuum":
			guest.aside = free_side(at, 9.0, sides(at, 13.0, 7.0), 3.2)
	return guest


## Places along the beach, in metres to the player's side: three on the side they look at, three on the other, and on.
func sides(at: float, first: float, step: float) -> Array:
	var toward := signf(Vector3(-sin(at), 0.0, cos(at)).dot(-cam.global_basis.z))
	if toward == 0.0:
		toward = 1.0
	var places := []
	for three in 3:
		for side in [toward, -toward]:
			for i in 3:
				places.append(side * (first + step * (three * 3 + i)))
	return places


## The first of some places along the beach, in metres to the player's side, with nothing solid in it and no other
## guest near.
func free_side(at: float, up: float, sides: Array, room: float) -> float:
	var ball := SphereShape3D.new()
	ball.radius = room
	var look := PhysicsShapeQueryParameters3D.new()
	look.shape = ball
	var player_only: Array[RID] = [player.get_rid()]
	look.exclude = player_only
	for side in sides:
		var taken := running.values().any(func(r):
			return r.get("guests", []).any(func(guest):
				return absf(guest.aside - side) < room * 2.0 and absf(guest.at - at) < 0.1))
		look.transform = Transform3D(Basis.IDENTITY, on_beach(at, up, side) + Vector3.UP * (room + 0.4))
		if not taken and world.get_world_3d().direct_space_state.intersect_shape(look, 1).is_empty():
			return side
	return sides[0]


## It shrinks away. Not one of ours any more, so nothing of it moves.
func send_home(guest: Dictionary) -> void:
	for part in guest.parts + [guest.tag]:
		if is_instance_valid(part):
			part.queue_free()
	if is_instance_valid(guest.node):
		var gone: Tween = guest.node.create_tween()
		gone.tween_property(guest.node, "scale", Vector3.ONE * 0.01, 0.3).set_ease(Tween.EASE_IN).set_trans(Tween.TRANS_BACK)
		gone.tween_callback(guest.node.queue_free)


## Metres from the middle of the bay to the water's edge, at an angle around it.
func shore(at: float) -> float:
	return helpers.shore_at(at, world.water_y, helpers._layout_r)


## A place on the sand, so many metres up from the water and so many along it.
func on_beach(at: float, up: float, aside: float) -> Vector3:
	at += aside / shore(at)
	var out := shore(at) + up
	return Vector3(cos(at) * out, world.ground_y(cos(at) * out, sin(at) * out), sin(at) * out)


## A place on the water so many metres from the beach, for something `half` metres to each side. When the temple is in
## the way, it's beside that: on one side (1) or the other (-1), as far from the beach, or as far as it's still in sight.
func in_bay(at: float, far: float, half: float, side := 1.0) -> Vector3:
	var edge := shore(at)
	var out := edge - far
	var least := TEMPLE + minf(half, (edge - TEMPLE) / 2.0)
	if out < least:
		at += side * acos(clampf((edge * edge + least * least - far * far) / (2.0 * edge * least), 0.17, 1.0))
		out = TEMPLE + minf(half, (shore(at) - TEMPLE) / 2.0)
	return Vector3(cos(at) * out, world.water_y, sin(at) * out)


## Where something is on its rounds in the bay, `wide` metres around a place so far from the beach, or flatter rounds
## between the temple and the beach.
func on_rounds(at: float, far: float, wide: float, turn: float) -> Vector3:
	var edge := shore(at)
	var room := (edge - TEMPLE) / 2.0
	var middle := maxf(edge - far, TEMPLE + room)
	var out := middle + minf(wide, 0.6 * room) * cos(turn)
	at += wide / middle * sin(turn)
	return Vector3(cos(at) * out, world.water_y, sin(at) * out)


## A place out over the bay, or beyond it: so many metres from the shore the player is at, and so far to their side.
func out_there(at: float, far: float, aside: float, height: float) -> Vector3:
	var inward := Vector3(-cos(at), 0.0, -sin(at))
	var side := Vector3(-sin(at), 0.0, cos(at))
	return -inward * (helpers._layout_r - far) + side * aside + Vector3.UP * height


## Part of a guest, when it has it.
func part_of(node: Node3D, called: String) -> Node3D:
	if not node.has_meta(called):
		return null
	var part = node.get_meta(called)
	return part if is_instance_valid(part) and part is Node3D else null


## Moves a lent helper, on every frame.
func tend(guest: Dictionary) -> void:
	var node: Node3D = guest.node
	var which: int = guest.which
	var at: float = guest.at
	var round: float = TAU * ROUND[guest.slot] / GUESTS
	var aside: float = ASIDE[guest.slot]
	node.scale = guest.scale
	match HELPERS[which]:
		"crab", "pelican", "camel", "robot":
			# On the wet sand, sipping
			var place := on_beach(at, 2.2, guest.aside) + Vector3.UP * float(node.get_meta("dy", 0.0))
			var sip := 0.5 + 0.5 * sin(clock * 3.0 + which + guest.slot * 1.7)
			node.position = place
			var facing := atan2(place.z, place.x)
			node.rotation = Vector3(0.0, -facing + PI, 0.0)
			node.scale = Vector3(1.0 + 0.03 * sip, 1.0 - 0.05 * sip, 1.0 + 0.03 * sip)
			var straw := part_of(node, "straw")
			var mouth: Vector2 = node.get_meta("mouth", Vector2(0.8, 0.5))
			if straw:
				var ahead := Vector3(-cos(facing), 0.0, -sin(facing))
				var lips := place + ahead * mouth.x + Vector3.UP * mouth.y
				var water := place + ahead * (mouth.x + 1.6)
				water.y = world.water_y - 0.15
				helpers.stretch(straw, lips, water)
		"whale", "tanker":
			# Around, out in the bay
			var whale: bool = HELPERS[which] == "whale"
			var turn := clock * (0.45 if whale else 0.15) + round
			var far := 36.0 if whale else 78.0
			var wide := 12.0 if whale else 26.0
			var place := on_rounds(at, far, wide, turn)
			var ahead := on_rounds(at, far, wide, turn + 0.05) - place
			node.position = place + Vector3.UP * (-1.6 if whale else 1.0)
			node.rotation = Vector3(0.0, atan2(ahead.x, ahead.z) - (PI / 2.0 if whale else 0.0), 0.0)
		"pump", "vacuum":
			# On the sand, its pipe or hose in the water. It shakes
			var pump: bool = HELPERS[which] == "pump"
			var place := on_beach(at, 9.0, guest.aside)
			var facing := atan2(place.z, place.x)
			node.position = place + Vector3.UP * 0.02 * sin(clock * 40.0)
			node.rotation = Vector3(0.0, -facing + PI, 0.0)
			var ahead := Vector3(-cos(facing), 0.0, -sin(facing))
			var out := place + ahead * 1.5 + Vector3.UP * (1.2 if pump else 4.2)
			var water := place + ahead * 17.0
			water.y = world.water_y - 0.3
			var over := (out + water) / 2.0 + Vector3.UP * (0.6 if pump else 5.0)
			lay(node, out, over, water)
		"spout":
			node.position = in_bay(at + 0.18 + 0.4 * aside, 130.0, 12.0)
			helpers._animate_spout(node, 100.0, clock, 0)
		"sun":
			node.position = out_there(at, 430.0, -150.0 + 120.0 * aside, 165.0)
			helpers._animate_sun(node, clock)
		"hole":
			node.position = out_there(at, 330.0, 110.0 + 150.0 * aside, 165.0)
			helpers._animate_black_hole(node, clock)
			var foot := Vector3(node.position.x, world.water_y, node.position.z)
			beam(node, foot, node.position - Vector3.UP * 14.0)
			var rise := part_of(node, "rise")
			if rise:
				rise.position = foot
		"ufo":
			node.position = on_rounds(at, 42.0, 9.0 + 2.0 * guest.slot, clock * 0.6 + round) \
				+ Vector3.UP * (21.0 + sin(clock * 1.3 + round))
			node.rotation.y = clock
			beam(node, Vector3(node.position.x, world.water_y, node.position.z), node.position - Vector3.UP * 1.5)
		"multistraw":
			var foot := in_bay(at - 0.12 + 0.2 * aside, 95.0, 8.0) - Vector3.UP * 2.0
			node.position = foot
			beam(node, foot, foot + out_there(at, helpers._layout_r + 150.0, -60.0, 330.0))
	# As if it were close, where the haze doesn't wash it out: it's as big on the screen from anywhere
	var seen_from := get_viewport().get_camera_3d().global_position
	var name_at: Vector3 = node.global_position + Vector3.UP * SHOWN[HELPERS[which]][2] - seen_from
	guest.tag.global_position = seen_from + name_at * minf(1.0, 25.0 / maxf(name_at.length(), 0.1))
	if guest.out:
		return
	# It grows past its size and back, then its straw, pipe or beam is there, and it drinks
	if not showing.has(guest):
		guest.pop = minf(guest.pop, clock)
	var grown := clampf((clock - guest.pop) / 0.5, 0.0, 1.0)
	guest.out = grown >= 1.0
	node.visible = grown > 0.0
	node.scale *= maxf(1.0 + 2.2 * pow(grown - 1.0, 3.0) + 1.2 * pow(grown - 1.0, 2.0), 0.01)
	guest.tag.visible = grown > 0.4
	for part in guest.parts:
		if is_instance_valid(part) and part is Node3D:
			part.visible = guest.out


## A guest's beam, column or straw, between two places.
func beam(node: Node3D, from: Vector3, to: Vector3) -> void:
	var col := part_of(node, "col")
	if col:
		helpers.stretch(col, from, to)


## The pump's pipe or the vacuum's hose, over an arch down to the water, and what sits at its end.
func lay(node: Node3D, from: Vector3, over: Vector3, to: Vector3) -> void:
	var hose = node.get_meta("hose", [])
	var bend := func(k: float) -> Vector3: return from.lerp(over, k).lerp(over.lerp(to, k), k)
	if hose is Array and not hose.is_empty():
		for i in hose.size():
			if is_instance_valid(hose[i]):
				helpers.stretch(hose[i], bend.call(float(i) / hose.size()), bend.call(float(i + 1) / hose.size()))
	var pipe := part_of(node, "pipe") as MeshInstance3D
	if pipe and not pipe.has_meta("laid"):
		pipe.set_meta("laid", true)
		var path := PackedVector3Array()
		for i in 13:
			path.append(bend.call(i / 12.0))
		pipe.global_transform = Transform3D.IDENTITY
		pipe.mesh = helpers._pipe_mesh(path, 0.35)
	for called in ["head", "vortex"]:
		var tip := part_of(node, called)
		if tip:
			tip.position = to + (Vector3.UP * 0.35 if called == "vortex" else Vector3.ZERO)
			if called == "vortex":
				tip.rotation.y = -clock * 5.0
	var fan := part_of(node, "fan")
	if fan:
		fan.rotate_object_local(Vector3.UP, 0.3)


## What the effects make of the view, once the game has placed the camera.
func view() -> void:
	var turn := 0.0
	if running.has("upside_down"):
		turn += PI
	if running.has("dizzy"):
		turn += sin(clock * 1.7) * 0.28
		cam.rotation.y += sin(clock * 1.1) * 0.06
	var quake := maxf(1.0 if running.has("earthquake") else 0.0, minf(shake, 1.0))
	if quake > 0.0:
		cam.h_offset = randf_range(-0.12, 0.12) * quake
		cam.v_offset = randf_range(-0.12, 0.12) * quake
		turn += randf_range(-0.02, 0.02) * quake
	else:
		cam.h_offset = 0.0
		cam.v_offset = 0.0
	cam.rotation.z = turn
	if running.has("tunnel_vision"):
		cam.fov = 26.0


## After the game moved the player.
func _physics_process(dt: float) -> void:
	if not playing():
		return
	var speed := player.velocity
	var times := (FAST if running.has("fast_walk") else 1.0) * (SLOW if running.has("slow_walk") else 1.0)
	if times != 1.0:
		# The rest of a longer step, or part of it back: the game works its speed out again every time
		player.velocity = Vector3(speed.x, 0.0, speed.z) * (times - 1.0)
		player.move_and_slide()
		player.velocity = speed
	if running.has("slippery") and not player.is_on_wall():
		player.velocity.x = lerpf(speed_was.x, speed.x, GRIP)
		player.velocity.z = lerpf(speed_was.z, speed.z, GRIP)
	if running.has("jumping") and player.is_on_floor():
		player.global_position.y += 0.05
		player.velocity.y = player.JUMP
	var falls: float = player.GRAVITY * dt
	if running.has("low_gravity") and not player.is_on_floor():
		# A third of it: a jump goes three times as high
		falls /= 3.0
		player.velocity.y += 2.0 * falls
	if running.has("high_jump") and on_floor and not player.is_on_floor() and player.velocity.y > 7.5 and carry.y == 0.0:
		carry.y = HIGH_JUMP
	on_floor = player.is_on_floor()
	if carry != Vector3.ZERO:
		carry_on(dt, falls)
	speed_was = player.velocity


## The rest of what carries them: the game lets nobody rise faster than a jump, and brakes them in the air.
func carry_on(dt: float, falls: float) -> void:
	var own := player.velocity
	player.velocity = Vector3(carry.x, maxf(carry.y - maxf(own.y, 0.0), 0.0), carry.z)
	player.move_and_slide()
	player.velocity = own
	if carry.y > 0.0:
		carry.y -= falls
		player.velocity.y = minf(carry.y, player.JUMP)
		if carry.y <= player.JUMP or player.is_on_ceiling():
			# The game can go on from here
			carry.y = 0.0
	var brake := exp(-(8.0 if player.is_on_floor() else 1.5) * dt)
	carry.x *= brake
	carry.z *= brake
	if Vector2(carry.x, carry.z).length() < 0.5:
		carry.x = 0.0
		carry.z = 0.0


## Turns the player's eyes on top of what they do themselves.
func turn(dt: float) -> void:
	if running.has("reverse_look") and not is_instance_valid(film):
		# As far as the game turned them since our last frame, but the other way
		player.yaw = look_was.x - wrapf(player.yaw - look_was.x, -PI, PI)
		player.pitch = clampf(2.0 * look_was.y - player.pitch, -1.5, 1.5)
	if spin_left > 0.0:
		var some := minf(dt, spin_left)
		spin_left -= some
		player.yaw += TAU * SPIN_TURNS * some / SPIN_TIME
	if player.yaw != look_was.x or player.pitch != look_was.y:
		player._apply_look()
	look_was = Vector2(player.yaw, player.pitch)


## Black after a few metres, the sky too: a sheet right before the camera that looks at how far each point is.
func black_fog() -> MeshInstance3D:
	var shader := Shader.new()
	shader.code = """
shader_type spatial;
render_mode unshaded, depth_test_disabled, depth_draw_never, cull_disabled, fog_disabled, shadows_disabled;
uniform sampler2D depth : hint_depth_texture, filter_nearest;
void vertex() { POSITION = vec4(VERTEX.xy, 1.0, 1.0); }
void fragment() {
	vec4 at = INV_PROJECTION_MATRIX * vec4(SCREEN_UV * 2.0 - 1.0, texture(depth, SCREEN_UV).r, 1.0);
	ALBEDO = vec3(0.0);
	ALPHA = smoothstep(1.2, 5.5, length(at.xyz / at.w));
}
"""
	var material := ShaderMaterial.new()
	material.shader = shader
	material.render_priority = 127
	var sheet := MeshInstance3D.new()
	var mesh := QuadMesh.new()
	mesh.size = Vector2(2, 2)
	mesh.material = material
	sheet.mesh = mesh
	sheet.extra_cull_margin = 16384.0
	return sheet
