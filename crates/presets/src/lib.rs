//! Preset files of the Ghostnote plugins: one sound (`.gnpreset`) or a pack of them (`.gnpack`).
//!
//! Both are JSON, described in `docs/PRESETS.md`. The sounds that come with a plugin are a pack like
//! any other. Files come from strangers, so everything read here is checked and limited; what the
//! values mean is up to the plugin.

pub mod library;

use std::fmt;

use serde_json::{Map, Number, Value as Json, json};

/// Newest version of the format this code can read.
pub const VERSION: u64 = 1;
/// Longest file that is read, in bytes.
pub const MAX_BYTES: usize = 4 << 20;
pub const MAX_PRESETS: usize = 1000;
/// Longest name of a preset, pack, author or category, in characters.
pub const MAX_NAME: usize = 60;

const PRESET: &str = "ghostnote-preset";
const PACK: &str = "ghostnote-pack";

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// In the unit the plugin shows: `35` for 35%, `420` for 420 ms.
    Number(f64),
    /// One of several choices, by its name.
    Choice(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub name: String,
    /// Empty when unknown.
    pub author: String,
    pub category: String,
    /// Parameter names and values. What is missing has the plugin's default.
    pub values: Vec<(String, Value)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pack {
    pub name: String,
    pub author: String,
    pub presets: Vec<Preset>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum File {
    Preset(Preset),
    Pack(Pack),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    TooBig,
    /// Not JSON, or JSON that is something else.
    NotAPreset,
    /// Made by a newer version of the plugin.
    TooNew,
    /// For the plugin with this name.
    OtherPlugin(String),
    /// The preset or pack has no name.
    NoName,
    Empty,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::TooBig => write!(f, "This file is too big to be a preset"),
            Error::NotAPreset => write!(f, "This is not a Ghostnote preset"),
            Error::TooNew => write!(f, "This preset needs a newer version of the plugin"),
            Error::OtherPlugin(name) => write!(f, "This preset is for another plugin: {name}"),
            Error::NoName => write!(f, "This preset has no name"),
            Error::Empty => write!(f, "This pack has no presets"),
        }
    }
}

impl std::error::Error for Error {}

/// Reads a preset or a pack made for `plugin`.
pub fn read(text: &str, plugin: &str) -> Result<File, Error> {
    if text.len() > MAX_BYTES {
        return Err(Error::TooBig);
    }
    let json: Json = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| Error::NotAPreset)?;
    let file = json.as_object().ok_or(Error::NotAPreset)?;
    let format = file.get("format").and_then(Json::as_str);
    if ![Some(PRESET), Some(PACK)].contains(&format) {
        return Err(Error::NotAPreset);
    }
    if file.get("version").and_then(Json::as_u64).ok_or(Error::NotAPreset)? > VERSION {
        return Err(Error::TooNew);
    }
    let made_for = label(file, "plugin");
    if made_for != plugin {
        return Err(Error::OtherPlugin(made_for));
    }
    if format == Some(PRESET) {
        return Ok(File::Preset(preset(file, "")?));
    }
    let (name, author) = (label(file, "name"), label(file, "author"));
    if name.is_empty() {
        return Err(Error::NoName);
    }
    let list = file.get("presets").and_then(Json::as_array).ok_or(Error::NotAPreset)?;
    if list.len() > MAX_PRESETS {
        return Err(Error::TooBig);
    }
    let presets = list
        .iter()
        .map(|p| preset(p.as_object().ok_or(Error::NotAPreset)?, &author))
        .collect::<Result<Vec<_>, _>>()?;
    if presets.is_empty() {
        return Err(Error::Empty);
    }
    Ok(File::Pack(Pack { name, author, presets }))
}

/// Writes what [`read`] reads.
pub fn write(file: &File, plugin: &str) -> String {
    let head = |format| {
        let mut head = Map::new();
        head.insert("format".into(), json!(format));
        head.insert("version".into(), json!(VERSION));
        head.insert("plugin".into(), json!(plugin));
        head
    };
    let json = match file {
        File::Preset(p) => {
            let mut json = head(PRESET);
            json.extend(preset_json(p, ""));
            json
        }
        File::Pack(pack) => {
            let mut json = head(PACK);
            json.insert("name".into(), json!(pack.name));
            if !pack.author.is_empty() {
                json.insert("author".into(), json!(pack.author));
            }
            let presets = pack.presets.iter().map(|p| Json::Object(preset_json(p, &pack.author))).collect();
            json.insert("presets".into(), Json::Array(presets));
            json
        }
    };
    format!("{:#}\n", Json::Object(json))
}

/// `author` made the pack, and the presets in it that don't name anybody else.
fn preset(json: &Map<String, Json>, author: &str) -> Result<Preset, Error> {
    let name = label(json, "name");
    if name.is_empty() {
        return Err(Error::NoName);
    }
    let own = label(json, "author");
    let values = json.get("values").and_then(Json::as_object).ok_or(Error::NotAPreset)?;
    let values = values.iter().filter_map(|(k, v)| {
        let v = match v {
            Json::Number(n) => Value::Number(n.as_f64()?),
            Json::String(s) => Value::Choice(s.clone()),
            _ => return None,
        };
        Some((k.clone(), v))
    });
    Ok(Preset {
        name,
        author: if own.is_empty() { author.to_string() } else { own },
        category: label(json, "category"),
        values: values.collect(),
    })
}

fn preset_json(p: &Preset, author: &str) -> Map<String, Json> {
    let mut json = Map::new();
    json.insert("name".into(), json!(p.name));
    if p.author != author {
        json.insert("author".into(), json!(p.author));
    }
    if !p.category.is_empty() {
        json.insert("category".into(), json!(p.category));
    }
    let values = p.values.iter().map(|(k, v)| {
        let v = match v {
            Value::Number(n) => number(*n),
            Value::Choice(s) => json!(s),
        };
        (k.clone(), v)
    });
    json.insert("values".into(), Json::Object(values.collect()));
    json
}

/// Short enough to read, exact enough to hear no difference.
fn number(n: f64) -> Json {
    let n = (n * 1000.0).round() / 1000.0;
    if n.fract() == 0.0 && n.abs() < 1e15 { json!(n as i64) } else { Number::from_f64(n).map_or(json!(0), Json::Number) }
}

fn label(json: &Map<String, Json>, key: &str) -> String {
    clean(json.get(key).and_then(Json::as_str).unwrap_or(""))
}

/// A name as it is shown: one line, not too long.
pub fn clean(text: &str) -> String {
    let words: Vec<_> = text.split(|c: char| c.is_whitespace() || c.is_control()).filter(|w| !w.is_empty()).collect();
    words.join(" ").chars().take(MAX_NAME).collect::<String>().trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(name: &str, author: &str) -> Preset {
        Preset {
            name: name.into(),
            author: author.into(),
            category: "Electric".into(),
            values: vec![("Tone".into(), Value::Number(62.5)), ("Amp".into(), Value::Choice("Lead".into()))],
        }
    }

    fn head(format: &str, rest: &str) -> String {
        format!(r#"{{"format":"{format}","version":1,"plugin":"test"{rest}}}"#)
    }

    #[test]
    fn files_survive_being_written_and_read() {
        let pack = Pack { name: "Mine".into(), author: "Ann".into(), presets: vec![sound("A", "Ann"), sound("B", "Bo")] };
        for file in [File::Preset(sound("A", "Ann")), File::Preset(sound("A", "")), File::Pack(pack)] {
            assert_eq!(read(&write(&file, "test"), "test"), Ok(file));
        }
    }

    #[test]
    fn wrong_files_are_refused_with_the_reason() {
        let err = |text: &str| read(text, "test").expect_err(text);
        for text in ["", "[]", "{}", "null", "MThd", r#"{"format":"ghostnote-preset"}"#] {
            assert_eq!(err(text), Error::NotAPreset, "{text}");
        }
        assert_eq!(err(&head(PRESET, r#","name":"A""#)), Error::NotAPreset);
        assert_eq!(err(&head(PRESET, r#","name":" ","values":{}"#)), Error::NoName);
        assert_eq!(err(&head(PACK, r#","name":"A","presets":[]"#)), Error::Empty);
        assert_eq!(err(&head(PACK, r#","name":"A","presets":[1]"#)), Error::NotAPreset);
        assert_eq!(err(r#"{"format":"ghostnote-pack","version":2,"plugin":"test"}"#), Error::TooNew);
        assert_eq!(err(r#"{"format":"ghostnote-pack","version":1,"plugin":"synth"}"#), Error::OtherPlugin("synth".into()));
        assert_eq!(err(&" ".repeat(MAX_BYTES + 1)), Error::TooBig);
        // Nested far too deep: an error, not a crash.
        assert_eq!(err(&"[".repeat(100_000)), Error::NotAPreset);
    }

    #[test]
    fn strange_contents_do_no_harm() {
        let long = "x".repeat(500);
        let text = head(PRESET, &format!(r#","new":[1],"name":"  Two\n\u0007lines {long}","values":{{"Tone":1e999}}"#));
        assert_eq!(read(&text, "test"), Err(Error::NotAPreset));
        let text = text.replace("1e999", r#"5,"Odd":[1],"None":null,"Yes":true"#);
        let Ok(File::Preset(p)) = read(&text, "test") else { panic!("{text}") };
        assert!(p.name.starts_with("Two lines xxx") && p.name.chars().count() == MAX_NAME, "{}", p.name);
        assert_eq!(p.values, [("Tone".to_string(), Value::Number(5.0))]);
    }
}
