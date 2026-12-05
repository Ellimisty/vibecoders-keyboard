use sha2::{Digest, Sha256};
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const DEFAULT_CONFIG: &str = concat!(
    "# Vibe Phrase Pad phrase list\n",
    "# One phrase per line. Blank lines and lines beginning with # are ignored.\n",
    "# Escapes: \\n = Enter, \\t = Tab, \\\\ = literal backslash, \\# = literal leading #.\n",
    "# After editing and saving this file, click Reload phrases. Each loaded revision is snapshotted by content hash.\n",
    "Yes\n",
    "Please continue\n",
    "Option 1\n",
    "Option 2\n",
    "Option 3\n",
    "All of them\n",
    "Continue implementing the plan\n",
    "Proceed with the recommended approach\n",
    "Use the simplest working solution\n",
    "Fix the errors and run the tests\n",
    "Write tests for this\n",
    "Explain what changed\n",
);

pub struct PhraseStore {
    working_path: PathBuf,
    objects_dir: PathBuf,
    history_path: PathBuf,
}

impl PhraseStore {
    pub fn open() -> io::Result<Self> {
        Self::open_in(default_data_dir()?)
    }

    pub fn open_in(root: PathBuf) -> io::Result<Self> {
        let working_path = root.join("phrases.txt");
        let objects_dir = root.join("objects");
        let history_path = root.join("history");
        fs::create_dir_all(&objects_dir)?;
        if !working_path.exists() {
            fs::write(&working_path, DEFAULT_CONFIG)?;
        }
        Ok(Self {
            working_path,
            objects_dir,
            history_path,
        })
    }

    pub fn working_path(&self) -> &Path {
        &self.working_path
    }

    pub fn load(&self) -> io::Result<Vec<String>> {
        let bytes = fs::read(&self.working_path)?;
        self.ingest_snapshot(&bytes)?;
        let text = String::from_utf8_lossy(&bytes);
        Ok(parse_phrases(&text))
    }

    pub fn undo(&self) -> io::Result<bool> {
        let current_bytes = fs::read(&self.working_path)?;
        self.ingest_snapshot(&current_bytes)?;
        let mut history = self.read_history()?;
        if history.len() < 2 {
            return Ok(false);
        }

        history.pop();
        let Some(previous_hash) = history.last().cloned() else {
            return Ok(false);
        };
        let object_path = self.object_path(&previous_hash);
        let bytes = fs::read(&object_path)?;
        if sha256_hex(&bytes) != previous_hash {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("content-addressed snapshot {previous_hash} failed hash verification"),
            ));
        }
        fs::write(&self.working_path, bytes)?;
        self.write_history(&history)?;
        Ok(true)
    }

    fn ingest_snapshot(&self, bytes: &[u8]) -> io::Result<String> {
        let hash = sha256_hex(bytes);
        let object_path = self.object_path(&hash);
        if !object_path.exists() {
            let temporary_path = self.objects_dir.join(format!("{hash}.tmp"));
            fs::write(&temporary_path, bytes)?;
            fs::rename(&temporary_path, &object_path)?;
        }

        let mut history = self.read_history()?;
        if history.last().map(String::as_str) != Some(hash.as_str()) {
            history.push(hash.clone());
            self.write_history(&history)?;
        }
        Ok(hash)
    }

    fn object_path(&self, hash: &str) -> PathBuf {
        self.objects_dir.join(format!("{hash}.txt"))
    }

    fn read_history(&self) -> io::Result<Vec<String>> {
        match fs::read_to_string(&self.history_path) {
            Ok(text) => Ok(text
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(ToOwned::to_owned)
                .collect()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => Err(error),
        }
    }

    fn write_history(&self, hashes: &[String]) -> io::Result<()> {
        let mut text = String::new();
        for hash in hashes {
            text.push_str(hash);
            text.push('\n');
        }
        fs::write(&self.history_path, text)
    }
}

pub fn parse_phrases(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim_end)
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(unescape_line)
        .filter(|line| !line.is_empty())
        .collect()
}

fn unescape_line(line: &str) -> String {
    let mut output = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            output.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') => output.push('\n'),
            Some('r') => output.push('\r'),
            Some('t') => output.push('\t'),
            Some('\\') => output.push('\\'),
            Some('#') => output.push('#'),
            Some(other) => {
                output.push('\\');
                output.push(other);
            }
            None => output.push('\\'),
        }
    }
    output
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(digest.len() * 2);
    for byte in digest {
        output.push(HEX[(byte >> 4) as usize] as char);
        output.push(HEX[(byte & 0x0f) as usize] as char);
    }
    output
}

fn default_data_dir() -> io::Result<PathBuf> {
    if let Some(path) = env::var_os("VIBE_PHRASE_PAD_DIR") {
        return Ok(PathBuf::from(path));
    }
    if let Some(appdata) = env::var_os("APPDATA") {
        return Ok(PathBuf::from(appdata).join("VibePhrasePad"));
    }
    let executable = env::current_exe()?;
    let parent = executable
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    Ok(parent.join("vibe-phrase-pad-data"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temporary_root(name: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time before epoch")
            .as_nanos();
        env::temp_dir().join(format!(
            "vibe-phrase-pad-{name}-{}-{stamp}",
            std::process::id()
        ))
    }

    #[test]
    fn parse_ignores_comments_and_unescapes_controls() {
        let parsed = parse_phrases(
            "# comment\nYes\n  Option 1  \nline one\\nline two\n\\# literal hash\na\\\\b\n",
        );
        assert_eq!(
            parsed,
            vec![
                "Yes".to_string(),
                "Option 1".to_string(),
                "line one\nline two".to_string(),
                "# literal hash".to_string(),
                "a\\b".to_string(),
            ]
        );
    }

    #[test]
    fn store_snapshots_by_content_hash_and_undoes_to_previous_revision() {
        let root = temporary_root("cas");
        let store = PhraseStore::open_in(root.clone()).expect("create store");
        let initial = store.load().expect("load defaults");
        assert!(initial.len() >= 12);
        assert_eq!(store.read_history().expect("read history").len(), 1);

        fs::write(store.working_path(), "Alpha\nBeta\n").expect("write revision");
        assert_eq!(store.load().expect("load revision"), vec!["Alpha", "Beta"]);
        assert_eq!(store.read_history().expect("read history").len(), 2);
        let object_count = fs::read_dir(root.join("objects"))
            .expect("list objects")
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".txt"))
            .count();
        assert_eq!(object_count, 2);

        assert!(store.undo().expect("undo"));
        assert_eq!(store.load().expect("load restored"), initial);
        assert!(!store.undo().expect("undo at oldest revision"));

        fs::write(store.working_path(), "Unsaved edit\n").expect("write unsaved edit");
        assert!(store.undo().expect("undo after unsaved edit"));
        assert_eq!(store.load().expect("load after unsaved undo"), initial);

        fs::remove_dir_all(root).expect("cleanup test store");
    }
}
