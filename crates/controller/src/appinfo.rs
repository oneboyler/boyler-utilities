//! Order 137: Steam's app cache `<Steam>\appcache\appinfo.vdf` (binary, read-only) - per game its type and the official
//! layouts its developer gave Steam per controller type (`config\steamcontrollerconfigdetails`).
//!
//! Format (SteamDatabase/SteamAppInfo; his file read Dec 9 = version 41): `u32 magic` (0x07564428 = v40, 0x07564429 =
//! v41), `u32 universe`, v41: `u64` offset of a string table (`u32 count` + that many NUL-ended strings). Then per app:
//! `u32 appid` (0 = end), `u32 size` (bytes after this field), 60 bytes of state / token / hashes, then binary KeyValues
//! (type byte, key, value; 0x00 block, 0x01 string, 0x02 int32, 0x07 uint64, 0x08 block end; v41 keys are `u32` indexes into
//! the string table, v40 keys NUL-ended strings).
//!
//! What it says about Steam's choice (his app cache + his Steam's own log, Dec 9): Rocket League lists one official layout
//! per controller type (`controller_ps4` 1700935741, `controller_generic` 1587909035, …, `enabled_branches` "default,…");
//! his DualSense Edge - no `controller_ps5` layout listed - got the `controller_generic` one ("Warming Config Cache 252950" →
//! "Loaded Config … 241100\1587909035"). Games that carry their own Steam Input files (`steaminputmanifestpath`,
//! `steamcontrollerconfigfileids`, `nativesteamcontroller`) are chosen otherwise (not read here).

use std::collections::{BTreeMap, BTreeSet};

/// One official layout a game lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Official {
    /// The workshop item (`steamapps\workshop\content\241100\<id>`).
    pub id: String,
    /// `controller_ps4`, `controller_xboxone`, `controller_generic` …
    pub controller_type: String,
    /// `enabled_branches` split at commas ("" = none).
    pub branches: Vec<String>,
}

/// What the app cache says about one game.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppInfo {
    /// `common\type` in lower case (`game`, `tool`, `application`, `dlc` …).
    pub kind: Option<String>,
    pub officials: Vec<Official>,
    /// The game brings its own Steam Input files / native support (Steam's choice is not read here).
    pub own_input: bool,
}

const V40: u32 = 0x0756_4428;
const V41: u32 = 0x0756_4429;
/// The 60 bytes between `size` and the KeyValues.
const HEAD: usize = 4 + 4 + 8 + 20 + 4 + 20;

/// A small binary KeyValues tree.
#[derive(Debug, Clone)]
enum Val {
    Block(Vec<(String, Val)>),
    Text(String),
    Num(i64),
}

impl Val {
    fn get(&self, key: &str) -> Option<&Val> {
        match self {
            Val::Block(v) => v.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v),
            _ => None,
        }
    }
    fn text(&self) -> Option<String> {
        match self {
            Val::Text(s) => Some(s.clone()),
            Val::Num(n) => Some(n.to_string()),
            Val::Block(_) => None,
        }
    }
}

struct Reader<'a> {
    b: &'a [u8],
    strs: Option<Vec<String>>,
}

impl Reader<'_> {
    fn u32_at(&self, i: usize) -> Option<u32> {
        Some(u32::from_le_bytes(self.b.get(i..i.checked_add(4)?)?.try_into().ok()?))
    }
    fn cstr(&self, i: usize) -> Option<(String, usize)> {
        let e = self.b.get(i..)?.iter().position(|c| *c == 0)?;
        Some((String::from_utf8_lossy(&self.b[i..i + e]).into_owned(), i + e + 1))
    }
    fn key(&self, i: usize) -> Option<(String, usize)> {
        match &self.strs {
            Some(s) => Some((s.get(self.u32_at(i)? as usize)?.clone(), i + 4)),
            None => self.cstr(i),
        }
    }
    /// One block's entries from `i` (after its type + key) to its end byte; `end` = the record's end.
    fn block(&self, mut i: usize, end: usize, depth: usize) -> Option<(Val, usize)> {
        if depth > 32 {
            return None;
        }
        let mut out = Vec::new();
        loop {
            if i >= end {
                return None;
            }
            let t = self.b[i];
            i += 1;
            if t == 8 {
                return Some((Val::Block(out), i));
            }
            let (k, j) = self.key(i)?;
            i = j;
            let v = match t {
                0 => {
                    let (v, j) = self.block(i, end, depth + 1)?;
                    i = j;
                    v
                }
                1 => {
                    let (s, j) = self.cstr(i)?;
                    i = j;
                    Val::Text(s)
                }
                2 | 3 | 4 | 6 => {
                    let n = self.u32_at(i)? as i32 as i64;
                    i += 4;
                    Val::Num(n)
                }
                7 | 10 => {
                    let n = u64::from_le_bytes(self.b.get(i..i + 8)?.try_into().ok()?) as i64;
                    i += 8;
                    Val::Num(n)
                }
                _ => return None, // a type this reader does not know: the record is not read (never guessed)
            };
            out.push((k, v));
        }
    }
}

/// The app cache's facts for `want` (other apps are skipped by their size, never decoded). `None` = not an app cache this
/// reader knows (another version, cut off); an app missing from the map = not in the cache or not readable.
pub fn read(bytes: &[u8], want: &BTreeSet<u32>) -> Option<BTreeMap<u32, AppInfo>> {
    let mut r = Reader { b: bytes, strs: None };
    let magic = r.u32_at(0)?;
    let mut i = match magic {
        V40 => 8,
        V41 => {
            let at = u64::from_le_bytes(bytes.get(8..16)?.try_into().ok()?) as usize;
            let n = r.u32_at(at)? as usize;
            let mut strs = Vec::with_capacity(n.min(1 << 20));
            let mut j = at + 4;
            for _ in 0..n {
                let (s, k) = r.cstr(j)?;
                strs.push(s);
                j = k;
            }
            r.strs = Some(strs);
            16
        }
        _ => return None,
    };
    let mut out = BTreeMap::new();
    loop {
        let id = r.u32_at(i)?;
        if id == 0 {
            return Some(out);
        }
        let size = r.u32_at(i + 4)? as usize;
        let end = (i + 8).checked_add(size)?;
        if end > bytes.len() {
            return None;
        }
        if want.contains(&id) && size > HEAD {
            let kv = i + 8 + HEAD;
            // the record is one block: type 0, key "appinfo", entries
            if bytes[kv] == 0 {
                if let Some((v, _)) = r.key(kv + 1).and_then(|(_, j)| r.block(j, end, 0)) {
                    out.insert(id, app(&v));
                }
            }
        }
        i = end;
    }
}

fn app(v: &Val) -> AppInfo {
    let kind = v.get("common").and_then(|c| c.get("type")).and_then(Val::text).map(|s| s.to_ascii_lowercase());
    let config = v.get("config");
    let mut officials = Vec::new();
    if let Some(Val::Block(items)) = config.and_then(|c| c.get("steamcontrollerconfigdetails")) {
        for (id, d) in items {
            officials.push(Official {
                id: id.clone(),
                controller_type: d.get("controller_type").and_then(Val::text).unwrap_or_default().to_ascii_lowercase(),
                branches: d
                    .get("enabled_branches")
                    .and_then(Val::text)
                    .unwrap_or_default()
                    .split(',')
                    .map(|s| s.trim().to_ascii_lowercase())
                    .filter(|s| !s.is_empty())
                    .collect(),
            });
        }
    }
    let own_input = config.is_some_and(|c| ["steaminputmanifestpath", "steamcontrollerconfigfileids", "nativesteamcontroller"].iter().any(|k| c.get(k).is_some()));
    AppInfo { kind, officials, own_input }
}

impl AppInfo {
    /// The ONE official layout Steam gives a new player of this controller type on the default branch (`controller_<type>`
    /// listed once with "default" in its branches); None = Steam's choice isn't sure from here (none / several listed, the
    /// game's own Steam Input files).
    pub fn official_for(&self, controller_type: &str) -> Option<&Official> {
        if self.own_input {
            return None;
        }
        let mut m = self.officials.iter().filter(|o| o.controller_type == controller_type && o.branches.iter().any(|b| b == "default"));
        let one = m.next()?;
        m.next().is_none().then_some(one)
    }

    /// Not something a controller plays (Steam's tools, redistributables, DLC, music, videos).
    pub fn is_playable(&self) -> bool {
        match self.kind.as_deref() {
            Some(k) => matches!(k, "game" | "demo" | "application" | "beta"),
            None => true,
        }
    }
}

/// Tests: an app cache in Steam's v41 shape from (appid, KeyValues) - `kv` as nested `(key, value)` lists.
pub mod build {
    /// A value of the test tree.
    pub enum V {
        B(Vec<(&'static str, V)>),
        S(&'static str),
        I(i32),
    }

    fn put(out: &mut Vec<u8>, strs: &mut Vec<String>, key: &str, v: &V) {
        let idx = match strs.iter().position(|s| s == key) {
            Some(i) => i,
            None => {
                strs.push(key.to_string());
                strs.len() - 1
            }
        } as u32;
        match v {
            V::B(items) => {
                out.push(0);
                out.extend(idx.to_le_bytes());
                for (k, v) in items {
                    put(out, strs, k, v);
                }
                out.push(8);
            }
            V::S(s) => {
                out.push(1);
                out.extend(idx.to_le_bytes());
                out.extend(s.as_bytes());
                out.push(0);
            }
            V::I(n) => {
                out.push(2);
                out.extend(idx.to_le_bytes());
                out.extend(n.to_le_bytes());
            }
        }
    }

    /// The whole file: header, the apps, the end mark, the string table.
    pub fn v41(apps: Vec<(u32, V)>) -> Vec<u8> {
        let mut strs = Vec::new();
        let mut body = Vec::new();
        for (id, v) in &apps {
            let mut kv = Vec::new();
            put(&mut kv, &mut strs, "appinfo", v);
            body.extend(id.to_le_bytes());
            body.extend(((super::HEAD + kv.len()) as u32).to_le_bytes());
            body.extend(vec![0u8; super::HEAD]);
            body.extend(kv);
        }
        body.extend(0u32.to_le_bytes());
        let mut out = Vec::new();
        out.extend(super::V41.to_le_bytes());
        out.extend(1u32.to_le_bytes());
        out.extend(((16 + body.len()) as u64).to_le_bytes());
        out.extend(body);
        out.extend((strs.len() as u32).to_le_bytes());
        for s in strs {
            out.extend(s.as_bytes());
            out.push(0);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::build::{v41, V};
    use super::*;

    fn rl() -> V {
        V::B(vec![
            ("common", V::B(vec![("name", V::S("Rocket League")), ("type", V::S("Game"))])),
            (
                "config",
                V::B(vec![
                    ("steamcontrollertemplateindex", V::I(1)),
                    (
                        "steamcontrollerconfigdetails",
                        V::B(vec![
                            ("1587909035", V::B(vec![("controller_type", V::S("controller_generic")), ("enabled_branches", V::S("default"))])),
                            ("1587916813", V::B(vec![("controller_type", V::S("controller_ps4")), ("enabled_branches", V::S(""))])),
                            ("1700935741", V::B(vec![("controller_type", V::S("controller_ps4")), ("enabled_branches", V::S("default,devqa,preview"))])),
                        ]),
                    ),
                ]),
            ),
        ])
    }

    #[test]
    fn reads_the_official_layouts_of_the_wanted_apps_only() {
        let tool = V::B(vec![("common", V::B(vec![("type", V::S("Tool"))]))]);
        let bytes = v41(vec![(228980, tool), (252950, rl())]);
        let got = read(&bytes, &[252950, 228980, 999].into_iter().collect()).unwrap();
        let rl = &got[&252950];
        assert_eq!(rl.kind.as_deref(), Some("game"));
        assert_eq!(rl.officials.len(), 3);
        assert_eq!(rl.official_for("controller_ps4").map(|o| o.id.as_str()), Some("1700935741"), "the default-branch ps4 one");
        assert_eq!(rl.official_for("controller_ps5"), None, "none listed: Steam's choice is not read here");
        assert!(got[&228980].kind.as_deref() == Some("tool") && !got[&228980].is_playable());
        assert!(!got.contains_key(&999));
        // an app not asked for is skipped, not decoded
        assert!(!read(&bytes, &[228980].into_iter().collect()).unwrap().contains_key(&252950));
    }

    #[test]
    fn unsure_cases_give_no_official_layout() {
        let two = V::B(vec![(
            "config",
            V::B(vec![(
                "steamcontrollerconfigdetails",
                V::B(vec![
                    ("1", V::B(vec![("controller_type", V::S("controller_ps4")), ("enabled_branches", V::S("default"))])),
                    ("2", V::B(vec![("controller_type", V::S("controller_ps4")), ("enabled_branches", V::S("default"))])),
                ]),
            )]),
        )]);
        let own = V::B(vec![(
            "config",
            V::B(vec![
                ("steaminputmanifestpath", V::S("input/manifest.vdf")),
                ("steamcontrollerconfigdetails", V::B(vec![("1", V::B(vec![("controller_type", V::S("controller_ps4")), ("enabled_branches", V::S("default"))]))])),
            ]),
        )]);
        let got = read(&v41(vec![(10, two), (20, own)]), &[10, 20].into_iter().collect()).unwrap();
        assert_eq!(got[&10].official_for("controller_ps4"), None, "two listed");
        assert_eq!(got[&20].official_for("controller_ps4"), None, "the game's own Steam Input files");
    }

    #[test]
    fn odd_files_are_refused() {
        assert!(read(b"", &BTreeSet::new()).is_none());
        assert!(read(&0x0756_442Au32.to_le_bytes(), &BTreeSet::new()).is_none(), "a newer version");
        let mut b = v41(vec![(252950, rl())]);
        let cut = b.len() - 40;
        b.truncate(cut);
        assert!(read(&b, &[252950].into_iter().collect()).is_none(), "cut off");
        // a string table "at the end of memory" / a record size past the file: refused, never a panic
        let mut b = v41(vec![(252950, rl())]);
        b[8..16].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(read(&b, &[252950].into_iter().collect()).is_none());
        let mut b = v41(vec![(252950, rl())]);
        b[20..24].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(read(&b, &[252950].into_iter().collect()).is_none());
    }
}
