//! A module file read as its front matter and its body, and placed in a
//! prompt as vision:curriculum:0 inserts a module: its name at level one, its
//! description at level two, and its own headings at level three or deeper.

use signal_belief_nexus::{Kind, ModuleName};

/// The level of a module's own shallowest heading in a prompt.
const OWN_HEADING_LEVEL: usize = 3;
/// The deepest heading Markdown has.
const DEEPEST_HEADING_LEVEL: usize = 6;
/// The line that opens and closes a module's front matter.
const FRONT_MATTER_FENCE: &str = "---";

/// A module file: the front matter between its two fences, if it opens
/// with one, and the body after it.
pub struct ModuleText<'a> {
    front_matter: Option<&'a str>,
    body: &'a str,
}

/// What a module's front matter says.
pub trait FrontMatter {
    /// The scalar values written under a key, in the order written.
    fn values(&self, key: &str) -> Vec<&str>;
    /// The description, one line, its quotes and block indicators read.
    fn description(&self) -> Option<String>;
}

/// A module as it stands in a prompt.
pub trait Placed {
    /// The module under its name and its description, its front matter left
    /// out, its own headings pushed down below them.
    fn placed(&self, name: &ModuleName) -> String;
}

impl<'a> From<&'a str> for ModuleText<'a> {
    fn from(content: &'a str) -> Self {
        let Some(rest) = content.strip_prefix(FRONT_MATTER_FENCE).and_then(|rest| {
            rest.strip_prefix("\r\n")
                .or_else(|| rest.strip_prefix('\n'))
        }) else {
            return Self {
                front_matter: None,
                body: content,
            };
        };
        let mut offset = 0;
        for line in rest.split_inclusive('\n') {
            if line.trim_end_matches(['\r', '\n']) == FRONT_MATTER_FENCE {
                return Self {
                    front_matter: Some(&rest[..offset]),
                    body: &rest[offset + line.len()..],
                };
            }
            offset += line.len();
        }
        Self {
            front_matter: None,
            body: content,
        }
    }
}

/// A module's body, as the module text holds it.
pub trait Bodied<'a> {
    /// The body after the front matter.
    fn body(&self) -> &'a str;
}

impl<'a> Bodied<'a> for ModuleText<'a> {
    fn body(&self) -> &'a str {
        self.body
    }
}

impl FrontMatter for ModuleText<'_> {
    fn values(&self, key: &str) -> Vec<&str> {
        self.front_matter
            .into_iter()
            .flat_map(str::lines)
            .filter_map(|line| line.split_once(':'))
            .filter(|(name, _)| name.trim() == key && !name.starts_with([' ', '\t']))
            .map(|(_, value)| value.trim())
            .collect()
    }

    fn description(&self) -> Option<String> {
        let front_matter = self.front_matter?;
        let mut lines = front_matter.lines();
        let value = lines
            .by_ref()
            .find_map(|line| line.strip_prefix("description:"))?
            .trim();
        let text = if value.starts_with(['|', '>']) {
            lines
                .take_while(|line| line.is_empty() || line.starts_with([' ', '\t']))
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
        } else if let Some(quoted) = value
            .strip_prefix('\'')
            .and_then(|rest| rest.strip_suffix('\''))
        {
            quoted.replace("''", "'")
        } else if let Some(quoted) = value
            .strip_prefix('"')
            .and_then(|rest| rest.strip_suffix('"'))
        {
            quoted.replace("\\\"", "\"").replace("\\\\", "\\")
        } else {
            value.to_owned()
        };
        (!text.trim().is_empty()).then(|| text.trim().to_owned())
    }
}

impl Placed for ModuleText<'_> {
    fn placed(&self, name: &ModuleName) -> String {
        let kind = match name.kind {
            Kind::Spirit => "Spirit",
            Kind::Intent => "Intent",
            Kind::Vision => "Vision",
            Kind::Knowledge => "Knowledge",
            Kind::Role => "Role",
        };
        let mut placed = format!("# {{ {kind} {} {} }}\n\n", name.subject.0, name.version.0);
        if let Some(description) = self.description() {
            placed.push_str("## ");
            placed.push_str(&description);
            placed.push_str("\n\n");
        }
        placed.push_str(&Body(self.body.trim_start_matches(['\r', '\n'])).nested());
        if !placed.ends_with('\n') {
            placed.push('\n');
        }
        placed
    }
}

/// A module's body as its source wrote it.
struct Body<'a>(&'a str);

/// Text placed under a module's name and description.
trait Nested {
    /// The text with its own headings pushed down together, so that its
    /// shallowest stands at level three; fenced code is left as written.
    fn nested(&self) -> String;
}

impl Nested for Body<'_> {
    fn nested(&self) -> String {
        let mut fence: Option<Fence> = None;
        let mut lines = Vec::new();
        for line in self.0.split_inclusive('\n') {
            let content = line.trim_start_matches(' ');
            let indent = line.len() - content.len();
            let read = if indent > 3 {
                BodyLine::Other(line)
            } else if let Some(open) = fence {
                if open.closes(content) {
                    fence = None;
                }
                BodyLine::Other(line)
            } else if let Some(opened) = Fence::opening(content) {
                fence = Some(opened);
                BodyLine::Other(line)
            } else {
                BodyLine::read(line, indent)
            };
            lines.push(read);
        }
        let shallowest = lines.iter().filter_map(BodyLine::level).min();
        let deeper = shallowest.map_or(0, |level| OWN_HEADING_LEVEL.saturating_sub(level));
        lines.into_iter().map(|line| line.pushed(deeper)).collect()
    }
}

/// An open fence of code: its character and how many of it opened it.
#[derive(Clone, Copy)]
struct Fence {
    character: u8,
    length: usize,
}

/// A fence of code that opens and closes.
trait Fencing: Sized {
    /// The fence a line of content opens, if it opens one.
    fn opening(content: &str) -> Option<Self>;

    /// Whether a line of content closes the fence.
    fn closes(&self, content: &str) -> bool;
}

impl Fencing for Fence {
    fn opening(content: &str) -> Option<Self> {
        let character = *content.as_bytes().first()?;
        if !matches!(character, b'`' | b'~') {
            return None;
        }
        let length = content
            .bytes()
            .take_while(|byte| *byte == character)
            .count();
        let information = &content[length..];
        (length >= 3 && !(character == b'`' && information.contains('`')))
            .then_some(Self { character, length })
    }

    fn closes(&self, content: &str) -> bool {
        let length = content
            .bytes()
            .take_while(|byte| *byte == self.character)
            .count();
        length >= self.length && content[length..].trim().is_empty()
    }
}

/// One line of a module's body, read for its heading.
enum BodyLine<'a> {
    Heading {
        indent: &'a str,
        level: usize,
        text: &'a str,
    },
    Other(&'a str),
}

/// A line of a module's body read for its heading.
trait Headed<'a>: Sized {
    /// A line outside fenced code, its indent at most three spaces.
    fn read(line: &'a str, indent: usize) -> Self;

    /// The level of the heading the line is, if it is one.
    fn level(&self) -> Option<usize>;

    /// The line with its heading pushed down by this many levels.
    fn pushed(self, deeper: usize) -> String;
}

impl<'a> Headed<'a> for BodyLine<'a> {
    fn read(line: &'a str, indent: usize) -> Self {
        let (indent, content) = line.split_at(indent);
        let level = content.bytes().take_while(|byte| *byte == b'#').count();
        let text = &content[level..];
        let closed = text.is_empty() || text.starts_with([' ', '\t', '\r', '\n']);
        if (1..=DEEPEST_HEADING_LEVEL).contains(&level) && closed {
            Self::Heading {
                indent,
                level,
                text,
            }
        } else {
            Self::Other(line)
        }
    }

    fn level(&self) -> Option<usize> {
        match self {
            Self::Heading { level, .. } => Some(*level),
            Self::Other(_) => None,
        }
    }

    fn pushed(self, deeper: usize) -> String {
        match self {
            Self::Heading {
                indent,
                level,
                text,
            } => format!(
                "{indent}{}{text}",
                "#".repeat((level + deeper).min(DEEPEST_HEADING_LEVEL))
            ),
            Self::Other(line) => line.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use signal_belief_nexus::{Subject, Version};

    fn name() -> ModuleName {
        ModuleName {
            kind: Kind::Vision,
            subject: Subject("belief-nexus".into()),
            version: Version(0),
        }
    }

    #[test]
    fn a_module_stands_under_its_name_and_description_without_its_front_matter() {
        let text = ModuleText::from(
            "---\ndescription: The Pattern Nexus.\nplacement: system\n---\n\n# The Pattern Nexus\n\nIt holds.\n\n## Signal\n\n```sh\n# a comment\n```\n",
        );
        assert_eq!(
            text.placed(&name()),
            "# { Vision belief-nexus 0 }\n\n## The Pattern Nexus.\n\n### The Pattern Nexus\n\nIt holds.\n\n#### Signal\n\n```sh\n# a comment\n```\n"
        );
        assert_eq!(text.values("placement"), vec!["system"]);
    }

    #[test]
    fn a_module_without_front_matter_or_description_keeps_its_body() {
        let text = ModuleText::from("### Deep\nBody");
        assert_eq!(
            text.placed(&name()),
            "# { Vision belief-nexus 0 }\n\n### Deep\nBody\n"
        );
        let empty = ModuleText::from("---\ndescription:\n---\nBody\n");
        assert_eq!(
            empty.placed(&name()),
            "# { Vision belief-nexus 0 }\n\nBody\n"
        );
    }

    #[test]
    fn quoted_and_block_descriptions_are_read_as_one_line() {
        assert_eq!(
            ModuleText::from("---\ndescription: 'It''s one.'\n---\n")
                .description()
                .as_deref(),
            Some("It's one.")
        );
        assert_eq!(
            ModuleText::from("---\ndescription: >-\n  Two\n  lines.\nplacement: system\n---\n")
                .description()
                .as_deref(),
            Some("Two lines.")
        );
    }

    #[test]
    fn an_unclosed_front_matter_is_body() {
        let text = ModuleText::from("---\nplacement: system\nNo closing fence.\n");
        assert!(text.values("placement").is_empty());
        assert_eq!(text.body(), "---\nplacement: system\nNo closing fence.\n");
    }
}
