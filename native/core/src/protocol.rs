//! Protocol tokio.mod.v1 (PROTOCOL.md): reading Tokio's requests and writing the replies. No Win32
//! and no game here, so `cargo test` covers it.

pub const SUBPROTOCOL: &str = "tokio.mod.v1";
pub const PORT: u16 = 37893;
pub const MAX_AMOUNT: i64 = 100_000_000;

pub const NOT_IN_GAME: &str = "not_in_game";
pub const UNKNOWN_ACTION: &str = "unknown_action";
pub const BAD_AMOUNT: &str = "bad_amount";
pub const NOT_NOW: &str = "not_now";
// The game will take it soon (a jumpscare playing, the player dying, loading): Tokio sends it again
pub const BUSY: &str = "busy";
pub const FAILED: &str = "failed";

/// An action Tokio asked for. `amount` is 0 for actions that take none. The rest is for the game to show:
/// `who` is the viewer who set it off and `cause` what they did, `name` the action's name in the
/// streamer's language and `text` the same with its amount. `waiting` is how many more of it Tokio still has, and
/// `counts` what they are ("Balls"), for an action the game shows on one counter with others: `waiting` has theirs too.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Request {
    pub id: i64,
    pub action: String,
    pub amount: i32,
    pub who: Option<String>,
    pub cause: Option<String>,
    pub name: Option<String>,
    pub text: Option<String>,
    pub waiting: i64,
    pub counts: Option<String>,
}

/// How an action went, without its request's id.
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    Done,
    Fail { code: &'static str, detail: String },
}

impl Reply {
    pub fn fail(code: &'static str, detail: impl Into<String>) -> Reply {
        Reply::Fail { code, detail: detail.into() }
    }

    pub fn to_json(&self, id: i64) -> String {
        match self {
            Reply::Done => format!("{{\"id\":{id},\"ok\":true}}"),
            Reply::Fail { code, detail } => {
                format!("{{\"id\":{id},\"ok\":false,\"code\":\"{code}\",\"detail\":{}}}", quote(detail))
            }
        }
    }
}

/// What an action ends with: done, or the reply that says why not.
pub type Done = Result<(), Reply>;

// The game threw or a call it needs is missing
impl From<String> for Reply {
    fn from(detail: String) -> Reply {
        Reply::fail(FAILED, detail)
    }
}

pub fn not_in_game(what: &str) -> Reply {
    Reply::fail(NOT_IN_GAME, format!("{what} missing"))
}

pub fn not_now(detail: impl Into<String>) -> Reply {
    Reply::fail(NOT_NOW, detail)
}

pub fn busy(detail: impl Into<String>) -> Reply {
    Reply::fail(BUSY, detail)
}

/// The id of the action every mod knows: nothing more of what was sent comes, like the rest of a rain.
const STOP: &str = "stop";

/// What one message from Tokio asks for.
#[derive(Debug, PartialEq)]
pub enum Parsed {
    Request(Request),
    Stop(i64),
    /// A reply to send right away: the action or the amount is wrong.
    Refuse(i64, Reply),
    /// No usable id, so no reply.
    Ignore,
}

/// Reads one message. `actions` holds each action id the game knows and whether it takes an amount.
pub fn parse(text: &str, actions: &[(&str, bool)]) -> Parsed {
    let Some(Json::Obj(fields)) = Json::parse(text) else {
        return Parsed::Ignore;
    };
    let get = |name: &str| fields.iter().find(|(k, _)| k == name).map(|(_, v)| v);

    let id = match get("id") {
        Some(Json::Num(raw)) => match integer(raw) {
            Some(id) if id > 0 => id,
            _ => return Parsed::Ignore,
        },
        _ => return Parsed::Ignore,
    };
    let action = match get("action") {
        Some(Json::Str(a)) => a.as_str(),
        _ => return Parsed::Refuse(id, Reply::fail(UNKNOWN_ACTION, "No action given.")),
    };
    if action == STOP {
        return Parsed::Stop(id);
    }
    let Some(&(_, takes_amount)) = actions.iter().find(|(a, _)| *a == action) else {
        return Parsed::Refuse(id, Reply::fail(UNKNOWN_ACTION, format!("Unknown action \"{action}\".")));
    };
    let text = |name: &str, max: usize| match get(name) {
        Some(Json::Str(s)) if !s.trim().is_empty() => Some(s.trim().chars().take(max).collect::<String>()),
        _ => None,
    };
    let (who, cause, counts) = (text("who", 50), text("cause", 60), text("counts", 30));
    let (name, text) = (text("name", 60), text("text", 60));
    let waiting = match get("waiting") {
        Some(Json::Num(raw)) => integer(raw).unwrap_or(0).max(0),
        _ => 0,
    };

    let mut amount = 0;
    if takes_amount {
        match get("amount") {
            Some(Json::Num(raw)) if matches!(integer(raw), Some(1..=MAX_AMOUNT)) => {
                amount = integer(raw).unwrap() as i32
            }
            _ => {
                let detail = format!("The amount must be a whole number from 1 to {MAX_AMOUNT}.");
                return Parsed::Refuse(id, Reply::fail(BAD_AMOUNT, detail));
            }
        }
    }
    Parsed::Request(Request { id, action: action.to_string(), amount, who, cause, name, text, waiting, counts })
}

// A whole number written without a fraction or exponent, as System.Text.Json's TryGetInt64 reads it
fn integer(raw: &str) -> Option<i64> {
    let digits = raw.strip_prefix('-').unwrap_or(raw);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    raw.parse().ok()
}

fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Just enough JSON for Tokio's messages: numbers stay as written, and what isn't read is skipped.
#[derive(Debug, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Num(String),
    Str(String),
    Arr,
    Obj(Vec<(String, Json)>),
}

// Deeper nesting is refused: a message of brackets would otherwise overflow the socket thread's stack
const MAX_DEPTH: usize = 32;

impl Json {
    fn parse(text: &str) -> Option<Json> {
        let mut p = Parser { s: text.as_bytes(), i: 0 };
        let value = p.value(0)?;
        p.ws();
        (p.i == p.s.len()).then_some(value)
    }
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn ws(&mut self) {
        while matches!(self.s.get(self.i), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.i += 1;
        }
    }

    fn eat(&mut self, b: u8) -> bool {
        self.ws();
        let ok = self.s.get(self.i) == Some(&b);
        if ok {
            self.i += 1;
        }
        ok
    }

    fn literal(&mut self, word: &str, value: Json) -> Option<Json> {
        self.s[self.i..].starts_with(word.as_bytes()).then(|| {
            self.i += word.len();
            value
        })
    }

    fn value(&mut self, depth: usize) -> Option<Json> {
        if depth > MAX_DEPTH {
            return None;
        }
        self.ws();
        match *self.s.get(self.i)? {
            b'{' => {
                self.i += 1;
                let mut fields = Vec::new();
                if self.eat(b'}') {
                    return Some(Json::Obj(fields));
                }
                loop {
                    self.ws();
                    let key = self.string()?;
                    if !self.eat(b':') {
                        return None;
                    }
                    fields.push((key, self.value(depth + 1)?));
                    if self.eat(b'}') {
                        return Some(Json::Obj(fields));
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            b'[' => {
                self.i += 1;
                if self.eat(b']') {
                    return Some(Json::Arr);
                }
                loop {
                    self.value(depth + 1)?;
                    if self.eat(b']') {
                        return Some(Json::Arr);
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            b'"' => self.string().map(Json::Str),
            b't' => self.literal("true", Json::Bool(true)),
            b'f' => self.literal("false", Json::Bool(false)),
            b'n' => self.literal("null", Json::Null),
            _ => self.number(),
        }
    }

    fn number(&mut self) -> Option<Json> {
        let start = self.i;
        let digits = |p: &mut Self| {
            let from = p.i;
            while matches!(p.s.get(p.i), Some(b'0'..=b'9')) {
                p.i += 1;
            }
            p.i > from
        };
        if self.s.get(self.i) == Some(&b'-') {
            self.i += 1;
        }
        if !digits(self) {
            return None;
        }
        if self.s.get(self.i) == Some(&b'.') {
            self.i += 1;
            if !digits(self) {
                return None;
            }
        }
        if matches!(self.s.get(self.i), Some(b'e' | b'E')) {
            self.i += 1;
            if matches!(self.s.get(self.i), Some(b'+' | b'-')) {
                self.i += 1;
            }
            if !digits(self) {
                return None;
            }
        }
        Some(Json::Num(std::str::from_utf8(&self.s[start..self.i]).ok()?.to_string()))
    }

    fn string(&mut self) -> Option<String> {
        if self.s.get(self.i) != Some(&b'"') {
            return None;
        }
        self.i += 1;
        let mut out = String::new();
        loop {
            let start = self.i;
            while !matches!(self.s.get(self.i), Some(b'"' | b'\\') | None) {
                if self.s[self.i] < 0x20 {
                    return None;
                }
                self.i += 1;
            }
            out.push_str(std::str::from_utf8(&self.s[start..self.i]).ok()?);
            match *self.s.get(self.i)? {
                b'"' => {
                    self.i += 1;
                    return Some(out);
                }
                _ => {
                    self.i += 1;
                    let c = match *self.s.get(self.i)? {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => {
                            let high = self.hex4()?;
                            if (0xD800..0xDC00).contains(&high) {
                                // A surrogate pair: the low half follows as its own \u escape
                                if self.s.get(self.i + 1..self.i + 3) != Some(b"\\u") {
                                    return None;
                                }
                                self.i += 2;
                                let low = self.hex4()?;
                                if !(0xDC00..0xE000).contains(&low) {
                                    return None;
                                }
                                char::from_u32(0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00))?
                            } else {
                                char::from_u32(high)?
                            }
                        }
                        _ => return None,
                    };
                    out.push(c);
                    self.i += 1;
                }
            }
        }
    }

    // Reads the four hex digits after the 'u' at self.i, leaving self.i on the last one
    fn hex4(&mut self) -> Option<u32> {
        let hex = std::str::from_utf8(self.s.get(self.i + 1..self.i + 5)?).ok()?;
        let value = u32::from_str_radix(hex, 16).ok()?;
        self.i += 4;
        Some(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACTIONS: &[(&str, bool)] = &[("rain_balls", true), ("night", false)];

    fn request(id: i64, action: &str, amount: i32, who: Option<&str>, cause: Option<&str>) -> Parsed {
        Parsed::Request(Request {
            id,
            action: action.into(),
            amount,
            who: who.map(Into::into),
            cause: cause.map(Into::into),
            ..Request::default()
        })
    }

    fn refusal_code(json: &str) -> (i64, &'static str) {
        match parse(json, ACTIONS) {
            Parsed::Refuse(id, Reply::Fail { code, .. }) => (id, code),
            other => panic!("{json}: {other:?}"),
        }
    }

    #[test]
    fn reads_a_request_with_an_amount() {
        let parsed = parse(r#"{"id": 7, "action": "rain_balls", "amount": 10, "extra": true}"#, ACTIONS);
        assert_eq!(parsed, request(7, "rain_balls", 10, None, None));
    }

    #[test]
    fn reads_who_and_what_they_did_trimmed_and_cut() {
        let long_cause = "b".repeat(70);
        let parsed =
            parse(&format!(r#"{{"id": 4, "action": "night", "who": "  Ana ", "cause": "{long_cause}"}}"#), ACTIONS);
        assert_eq!(parsed, request(4, "night", 0, Some("Ana"), Some(&"b".repeat(60))));

        let parsed = parse(&format!(r#"{{"id": 5, "action": "night", "who": "{}"}}"#, "a".repeat(60)), ACTIONS);
        assert_eq!(parsed, request(5, "night", 0, Some(&"a".repeat(50)), None));

        // Blank or not text reads as none
        let parsed = parse(r#"{"id": 6, "action": "rain_balls", "amount": 2, "who": " ", "cause": 3}"#, ACTIONS);
        assert_eq!(parsed, request(6, "rain_balls", 2, None, None));
    }

    #[test]
    fn reads_what_the_action_is_called() {
        let parsed = parse(r#"{"id": 7, "action": "night", "name": "Noche", "text": " Noche 10 s"}"#, ACTIONS);
        let Parsed::Request(request) = parsed else { panic!("{parsed:?}") };
        assert_eq!((request.name.as_deref(), request.text.as_deref()), (Some("Noche"), Some("Noche 10 s")));
    }

    #[test]
    fn reads_how_many_more_tokio_has() {
        for (waiting, read) in [("15000", 15_000), ("-3", 0), ("1.5", 0), ("\"9\"", 0)] {
            let json = format!(r#"{{"id": 7, "action": "rain_balls", "amount": 10, "waiting": {waiting}}}"#);
            let Parsed::Request(request) = parse(&json, ACTIONS) else { panic!("{json}") };
            assert_eq!(request.waiting, read);
        }
    }

    #[test]
    fn reads_escapes() {
        let parsed = parse(r#"{"id": 8, "action": "night", "who": "A\"n\\a \u00e9\ud83d\ude00"}"#, ACTIONS);
        assert_eq!(parsed, request(8, "night", 0, Some("A\"n\\a é😀"), None));
    }

    #[test]
    fn ignores_the_amount_of_an_action_that_takes_none() {
        assert_eq!(parse(r#"{"id": 3, "action": "night", "amount": 5}"#, ACTIONS), request(3, "night", 0, None, None));
    }

    #[test]
    fn gives_no_reply_without_an_id() {
        for json in [
            r#"{"action": "night"}"#,
            r#"{"id": 0, "action": "night"}"#,
            r#"{"id": -2, "action": "night"}"#,
            r#"{"id": "7", "action": "night"}"#,
            r#"{"id": 1.5, "action": "night"}"#,
            r#"{"id": 1e2, "action": "night"}"#,
            "[1]",
            "not json",
            r#"{"id": 7, "action": "night"} trailing"#,
            &format!(r#"{{"id": 7, "x": {}{}}}"#, "[".repeat(1000), "]".repeat(1000)),
        ] {
            assert_eq!(parse(json, ACTIONS), Parsed::Ignore, "{json}");
        }
    }

    #[test]
    fn reads_a_stop_which_no_catalog_lists() {
        assert_eq!(parse(r#"{"id":7,"action":"stop"}"#, &[("stop", true)]), Parsed::Stop(7));
        assert_eq!(parse(r#"{"action":"stop"}"#, &[]), Parsed::Ignore);
    }

    #[test]
    fn refuses_an_unknown_action() {
        for json in [r#"{"id": 9, "action": "jump"}"#, r#"{"id": 9}"#, r#"{"id": 9, "action": 4}"#] {
            assert_eq!(refusal_code(json), (9, UNKNOWN_ACTION), "{json}");
        }
    }

    #[test]
    fn refuses_a_bad_amount() {
        for json in [
            r#"{"id": 4, "action": "rain_balls"}"#,
            r#"{"id": 4, "action": "rain_balls", "amount": 0}"#,
            r#"{"id": 4, "action": "rain_balls", "amount": 100000001}"#,
            r#"{"id": 4, "action": "rain_balls", "amount": 2.5}"#,
            r#"{"id": 4, "action": "rain_balls", "amount": "10"}"#,
            r#"{"id": 4, "action": "rain_balls", "amount": 99999999999999999999}"#,
        ] {
            assert_eq!(refusal_code(json), (4, BAD_AMOUNT), "{json}");
        }
    }

    #[test]
    fn takes_the_amounts_at_the_ends() {
        for amount in [1, 100_000_000] {
            let parsed = parse(&format!(r#"{{"id": 1, "action": "rain_balls", "amount": {amount}}}"#), ACTIONS);
            assert_eq!(parsed, request(1, "rain_balls", amount, None, None));
        }
    }

    #[test]
    fn writes_replies() {
        assert_eq!(Reply::Done.to_json(7), r#"{"id":7,"ok":true}"#);
        assert_eq!(
            Reply::fail(NOT_IN_GAME, "BallService missing").to_json(7),
            r#"{"id":7,"ok":false,"code":"not_in_game","detail":"BallService missing"}"#
        );
        assert_eq!(
            Reply::fail(FAILED, "a \"b\"\n\u{1}").to_json(2),
            r#"{"id":2,"ok":false,"code":"failed","detail":"a \"b\"\n\u0001"}"#
        );
    }
}
