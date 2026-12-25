//! Decisions are immutable snapshots for this session. Only explicit exports touch disk.
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, PartialEq)]
pub struct Excerpt {
    pub model: String,
    pub quote: String,
}

pub struct Decision {
    pub title: String,
    pub question: String,
    pub files: Vec<String>,
    pub excerpts: Vec<Excerpt>,
    pub note: String,
}

impl Decision {
    pub fn markdown(&self) -> String {
        let mut parts = vec![
            format!("# {}", self.title),
            self.question.clone(),
            self.note.clone(),
            "## Excerpts".into(),
        ];
        for item in &self.excerpts {
            parts.push(format!(
                "> {}\n\n— {}",
                item.quote.replace('\n', "\n> "),
                item.model
            ));
        }
        parts.push("## Context".into());
        parts.extend(self.files.clone());
        parts.push("Formation · Synthetic demonstration\n".into());
        parts.join("\n\n")
    }

    pub fn export(&self, directory: &Path) -> io::Result<PathBuf> {
        fs::create_dir_all(directory)?;
        for i in 0..1000 {
            let name = if i == 0 {
                "formation-decision.md".to_owned()
            } else {
                format!("formation-decision-{i}.md")
            };
            let path = directory.join(name);
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
            match options.open(&path) {
                Ok(mut file) => {
                    file.write_all(self.markdown().as_bytes())?;
                    file.sync_all()?;
                    return Ok(path);
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "No available export filename",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn export_keeps_existing_files_and_attribution() {
        let dir = std::env::temp_dir().join(format!(
            "formation-export-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let old = dir.join("formation-decision.md");
        fs::write(&old, "keep").unwrap();
        let d = Decision {
            title: "Title".into(),
            question: "How?".into(),
            files: vec!["policy.md".into()],
            note: "Test it".into(),
            excerpts: vec![Excerpt {
                model: "Qwen".into(),
                quote: "Check".into(),
            }],
        };
        let path = d.export(&dir).unwrap();
        assert_eq!(fs::read_to_string(old).unwrap(), "keep");
        let text = fs::read_to_string(path).unwrap();
        assert!(
            text.contains("Test it")
                && text.contains("> Check\n\n— Qwen")
                && text.contains("policy.md")
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
