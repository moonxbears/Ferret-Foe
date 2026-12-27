//! Pure-Rust strict parser and variant enums for `godot/data/story_config.cfg` (Godot-free).
//! Rejects unknown sections, unknown keys, unsupported versions, malformed lines, missing required
//! keys, duplicate keys, and invalid enum values with line-numbered `Err` messages.

/// Current schema version expected in `[meta] version`.
pub const STORY_CONFIG_SCHEMA_VERSION: u32 = 1;

/// Founder <-> Ferret relationship decision from `docs/story.md` §7.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RelationshipVariant {
    #[default]
    OptionB,
    OptionA,
}

impl RelationshipVariant {
    pub const ALL: [Self; 2] = [Self::OptionB, Self::OptionA];

    /// Exact canonical string identifier matching `story_config.cfg`.
    pub const fn id(self) -> &'static str {
        match self {
            Self::OptionB => "OptionB",
            Self::OptionA => "OptionA",
        }
    }

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw {
            "OptionB" => Some(Self::OptionB),
            "OptionA" => Some(Self::OptionA),
            _ => None,
        }
    }
}

/// Antagonist faction naming decision from `docs/story.md` §7.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FactionVariant {
    #[default]
    TidyCorp,
    MinistryOfStillness,
}

impl FactionVariant {
    pub const ALL: [Self; 2] = [Self::TidyCorp, Self::MinistryOfStillness];

    /// Exact canonical string identifier matching `story_config.cfg`.
    pub const fn id(self) -> &'static str {
        match self {
            Self::TidyCorp => "TidyCorp",
            Self::MinistryOfStillness => "MinistryOfStillness",
        }
    }

    /// Human-readable faction title for copy swaps and signage.
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::TidyCorp => "The Tidy Corporation",
            Self::MinistryOfStillness => "Ministry of Stillness",
        }
    }

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw {
            "TidyCorp" => Some(Self::TidyCorp),
            "MinistryOfStillness" => Some(Self::MinistryOfStillness),
            _ => None,
        }
    }
}

/// Recurring clue mark placed on all 4 Shinies (`docs/story.md` §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ClueMarkVariant {
    #[default]
    ChippedGoldStar,
    CrayonInitial,
    TinyRedRibbon,
}

impl ClueMarkVariant {
    pub const ALL: [Self; 3] = [
        Self::ChippedGoldStar,
        Self::CrayonInitial,
        Self::TinyRedRibbon,
    ];

    /// Exact canonical string identifier matching `story_config.cfg`.
    pub const fn id(self) -> &'static str {
        match self {
            Self::ChippedGoldStar => "ChippedGoldStar",
            Self::CrayonInitial => "CrayonInitial",
            Self::TinyRedRibbon => "TinyRedRibbon",
        }
    }

    /// Shader uniform `mark_variant` index consumed by `story_sticker.gdshader`.
    pub const fn shader_variant_index(self) -> i32 {
        match self {
            Self::ChippedGoldStar => 0,
            Self::CrayonInitial => 1,
            Self::TinyRedRibbon => 2,
        }
    }

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw {
            "ChippedGoldStar" => Some(Self::ChippedGoldStar),
            "CrayonInitial" => Some(Self::CrayonInitial),
            "TinyRedRibbon" => Some(Self::TinyRedRibbon),
            _ => None,
        }
    }
}

/// Parsed creative-decision gates for the story runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StoryConfig {
    pub relationship: RelationshipVariant,
    pub faction: FactionVariant,
    pub clue_mark: ClueMarkVariant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConfigSection {
    None,
    Meta,
    Decisions,
}

#[derive(Default)]
struct ConfigBuilder {
    version: Option<u32>,
    relationship: Option<RelationshipVariant>,
    faction: Option<FactionVariant>,
    clue_mark: Option<ClueMarkVariant>,
}

/// Strictly parse `story_config.cfg` text with line-numbered errors and zero silent fallbacks.
pub fn parse_story_config(text: &str) -> Result<StoryConfig, String> {
    let mut section = ConfigSection::None;
    let mut builder = ConfigBuilder::default();

    for (line_idx, raw_line) in text.lines().enumerate() {
        let line_no = line_idx + 1;
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') {
            section = parse_section_header(line, line_no)?;
            continue;
        }
        let Some((raw_key, raw_val)) = line.split_once('=') else {
            return Err(format!("line {line_no}: malformed entry '{line}'; expected 'key = value'"));
        };
        let key = raw_key.trim();
        let val = raw_val.trim();
        if key.is_empty() {
            return Err(format!("line {line_no}: empty key before '='"));
        }
        match section {
            ConfigSection::None => {
                return Err(format!("line {line_no}: key '{key}' appears outside any section"));
            }
            ConfigSection::Meta => parse_meta_entry(key, val, line_no, &mut builder)?,
            ConfigSection::Decisions => parse_decision_entry(key, val, line_no, &mut builder)?,
        }
    }

    finalize_config(builder)
}

fn parse_section_header(line: &str, line_no: usize) -> Result<ConfigSection, String> {
    let Some(name) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) else {
        return Err(format!("line {line_no}: malformed section header '{line}'"));
    };
    match name.trim() {
        "meta" => Ok(ConfigSection::Meta),
        "decisions" => Ok(ConfigSection::Decisions),
        other => Err(format!("line {line_no}: unknown section '[{other}]'")),
    }
}

fn parse_meta_entry(
    key: &str,
    val: &str,
    line_no: usize,
    builder: &mut ConfigBuilder,
) -> Result<(), String> {
    match key {
        "version" => {
            if builder.version.is_some() {
                return Err(format!("line {line_no}: duplicate key 'version' in [meta]"));
            }
            let parsed = val.parse::<u32>().map_err(|_| {
                format!("line {line_no}: invalid integer version '{val}'")
            })?;
            if parsed != STORY_CONFIG_SCHEMA_VERSION {
                return Err(format!(
                    "line {line_no}: unsupported story config version {parsed} (expected {STORY_CONFIG_SCHEMA_VERSION})"
                ));
            }
            builder.version = Some(parsed);
            Ok(())
        }
        other => Err(format!("line {line_no}: unknown key '{other}' in [meta]")),
    }
}

fn parse_decision_entry(
    key: &str,
    val: &str,
    line_no: usize,
    builder: &mut ConfigBuilder,
) -> Result<(), String> {
    match key {
        "relationship" => {
            if builder.relationship.is_some() {
                return Err(format!("line {line_no}: duplicate key 'relationship' in [decisions]"));
            }
            let parsed = RelationshipVariant::from_id(val).ok_or_else(|| {
                format!("line {line_no}: invalid relationship '{val}' (expected OptionB or OptionA)")
            })?;
            builder.relationship = Some(parsed);
            Ok(())
        }
        "faction" => {
            if builder.faction.is_some() {
                return Err(format!("line {line_no}: duplicate key 'faction' in [decisions]"));
            }
            let parsed = FactionVariant::from_id(val).ok_or_else(|| {
                format!(
                    "line {line_no}: invalid faction '{val}' (expected TidyCorp or MinistryOfStillness)"
                )
            })?;
            builder.faction = Some(parsed);
            Ok(())
        }
        "clue_mark" => {
            if builder.clue_mark.is_some() {
                return Err(format!("line {line_no}: duplicate key 'clue_mark' in [decisions]"));
            }
            let parsed = ClueMarkVariant::from_id(val).ok_or_else(|| {
                format!(
                    "line {line_no}: invalid clue_mark '{val}' (expected ChippedGoldStar, CrayonInitial, or TinyRedRibbon)"
                )
            })?;
            builder.clue_mark = Some(parsed);
            Ok(())
        }
        other => Err(format!("line {line_no}: unknown key '{other}' in [decisions]")),
    }
}

fn finalize_config(builder: ConfigBuilder) -> Result<StoryConfig, String> {
    if builder.version.is_none() {
        return Err("missing required [meta] version".to_string());
    }
    let relationship = builder
        .relationship
        .ok_or_else(|| "missing required [decisions] relationship".to_string())?;
    let faction = builder
        .faction
        .ok_or_else(|| "missing required [decisions] faction".to_string())?;
    let clue_mark = builder
        .clue_mark
        .ok_or_else(|| "missing required [decisions] clue_mark".to_string())?;
    Ok(StoryConfig {
        relationship,
        faction,
        clue_mark,
    })
}
