//! Named sets of detectors. The flags in `Settings` stay the live values, and
//! choosing a profile copies its rules over them. Private terms, regex patterns
//! and credential detection apply to every profile.
use super::Settings;
use serde::{Deserialize, Serialize};

const MAX_CUSTOM: usize = 8;
const MAX_NAME: usize = 24;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Rules {
    pub email: bool,
    pub ipv4: bool,
    pub ipv6: bool,
    pub cards: bool,
    pub qr: bool,
    pub paths: bool,
    pub identifiers: bool,
    pub strict: bool,
}
impl Default for Rules {
    fn default() -> Self {
        Profile::Personal.preset().unwrap()
    }
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub enum Profile {
    Developer,
    Personal,
    Streaming,
    Custom(usize),
}
pub const PRESETS: [(Profile, &str); 3] = [
    (Profile::Developer, "Developer"),
    (Profile::Personal, "Personal"),
    (Profile::Streaming, "Streaming"),
];
impl Profile {
    fn preset(self) -> Option<Rules> {
        let personal = Rules {
            email: true,
            ipv4: true,
            ipv6: true,
            cards: true,
            qr: true,
            paths: true,
            identifiers: false,
            strict: false,
        };
        match self {
            // One in ten long numeric IDs in a log passes the card checksum.
            Self::Developer => Some(Rules {
                cards: false,
                ..personal
            }),
            Self::Personal => Some(personal),
            // Nobody can review a live stream, so prefer masking too much.
            Self::Streaming => Some(Rules {
                identifiers: true,
                strict: true,
                ..personal
            }),
            Self::Custom(_) => None,
        }
    }
}
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Custom {
    pub name: String,
    #[serde(default)]
    pub rules: Rules,
}
impl Settings {
    pub fn rules(&self) -> Rules {
        Rules {
            email: self.email,
            ipv4: self.ipv4,
            ipv6: self.ipv6,
            cards: self.cards,
            qr: self.qr,
            paths: self.paths,
            identifiers: self.identifiers,
            strict: self.strict,
        }
    }
    fn set_rules(&mut self, r: Rules) {
        self.email = r.email;
        self.ipv4 = r.ipv4;
        self.ipv6 = r.ipv6;
        self.cards = r.cards;
        self.qr = r.qr;
        self.paths = r.paths;
        self.identifiers = r.identifiers;
        self.strict = r.strict;
    }
    /// Whether a scan with either of these settings finds the same areas.
    /// Strict mode only filters what is shown, so it needs no new scan.
    pub fn same_scan(&self, other: &Self) -> bool {
        let rules = |s: &Self| Rules {
            strict: false,
            ..s.rules()
        };
        rules(self) == rules(other)
            && self.bleed == other.bleed
            && self.literals == other.literals
            && self.patterns == other.patterns
    }
    pub fn profiles(&self) -> Vec<(Profile, &str)> {
        let custom = self.custom.iter().enumerate();
        PRESETS
            .into_iter()
            .chain(custom.map(|(i, c)| (Profile::Custom(i), c.name.as_str())))
            .collect()
    }
    pub fn profile_name(&self) -> &str {
        self.profiles()
            .into_iter()
            .find(|(p, _)| *p == self.profile)
            .map_or("Custom", |(_, name)| name)
    }
    pub fn rules_of(&self, profile: Profile) -> Option<Rules> {
        match profile {
            Profile::Custom(i) => self.custom.get(i).map(|c| c.rules),
            preset => preset.preset(),
        }
    }
    pub fn choose(&mut self, profile: Profile) {
        if let Some(rules) = self.rules_of(profile) {
            self.profile = profile;
            self.set_rules(rules);
        }
    }
    /// The active custom profile, if the active one is not a preset.
    pub fn active_custom(&mut self) -> Option<&mut Custom> {
        match self.profile {
            Profile::Custom(i) => self.custom.get_mut(i),
            _ => None,
        }
    }
    /// Copy the current rules to a new custom profile and make it active.
    pub fn add_custom(&mut self) -> Result<(), String> {
        if self.custom.len() >= MAX_CUSTOM {
            return Err(format!(
                "Use at most {MAX_CUSTOM} custom profiles. Delete one first."
            ));
        }
        let name = (1..)
            .map(|n| match n {
                1 => "Custom".to_owned(),
                n => format!("Custom {n}"),
            })
            .find(|name| !self.taken(name, None))
            .unwrap();
        self.profile = Profile::Custom(self.custom.len());
        self.custom.push(Custom {
            name,
            rules: self.rules(),
        });
        Ok(())
    }
    /// Remove the active custom profile. Its rules must not linger unnamed.
    pub fn delete_custom(&mut self) {
        if let Profile::Custom(i) = self.profile {
            if i < self.custom.len() {
                self.custom.remove(i);
            }
            self.choose(Profile::Personal);
        }
    }
    /// Change one detector. Presets are fixed, so changing one starts a custom copy.
    pub fn edit_rules(&mut self, change: impl FnOnce(&mut Rules)) -> Result<(), String> {
        if self.active_custom().is_none() {
            self.add_custom()?;
        }
        let mut rules = self.rules();
        change(&mut rules);
        self.set_rules(rules);
        self.remember();
        Ok(())
    }
    /// Store the live rules in the active custom profile. On a preset, strict mode
    /// is a temporary override that lasts until another profile is chosen.
    pub fn remember(&mut self) {
        let rules = self.rules();
        if let Some(c) = self.active_custom() {
            c.rules = rules;
        }
    }
    fn taken(&self, name: &str, except: Option<usize>) -> bool {
        self.profiles().iter().any(|(p, other)| {
            except.map(Profile::Custom) != Some(*p) && other.to_lowercase() == name.to_lowercase()
        })
    }
    pub fn check_names(&mut self) -> Result<(), String> {
        for i in 0..self.custom.len() {
            let words: Vec<_> = self.custom[i].name.split_whitespace().collect();
            let name = words.join(" ");
            if name.is_empty() {
                return Err("Every profile needs a name".into());
            }
            if name.chars().count() > MAX_NAME {
                return Err(format!("Use at most {MAX_NAME} characters in a name"));
            }
            self.custom[i].name = name;
        }
        match (0..self.custom.len()).find(|&i| self.taken(&self.custom[i].name, Some(i))) {
            Some(i) => Err(format!(
                "There is already a profile named {}",
                self.custom[i].name
            )),
            None => Ok(()),
        }
    }
    /// Match the profile to the flags in a loaded file. Files from before profiles
    /// have flags only, and those must keep deciding what gets masked.
    pub fn settle(&mut self) {
        if self.active_custom().is_some() {
            return self.remember();
        }
        let live = self.rules();
        let fits = |p: Profile| {
            p.preset().is_some_and(|r| {
                Rules {
                    strict: live.strict,
                    ..r
                } == live
            })
        };
        if fits(self.profile) {
            return;
        }
        if let Some((p, _)) = PRESETS.into_iter().find(|(p, _)| fits(*p)) {
            self.profile = p;
        } else if self.add_custom().is_err() {
            let last = self.custom.len() - 1;
            self.profile = Profile::Custom(last);
            self.remember();
        }
    }
}
