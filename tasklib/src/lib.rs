extern crate directories;

pub mod model {
    use serde::{Deserialize, Serialize};
    use std::{fmt, str::FromStr};

    #[derive(Debug, Serialize, Deserialize)]
    pub struct FileModel {
        meta: Meta,
        pub tasks: Vec<Task>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    pub struct Meta {
        version: u32,
        next_id: u64,
    }

    #[derive(Debug, Serialize, Deserialize)]
    pub struct Task {
        pub task_id: u64,
        pub title: String,
        pub description: Option<String>,
        pub tags: Vec<String>,
        pub status: Status,
        pub priority: Priority,
    }

    #[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
    #[serde(rename_all = "kebab-case")]
    pub enum Status {
        InProgress,
        Finished,
    }

    impl fmt::Display for Status {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{}", serde_json::to_string(self).unwrap().trim_matches('"'))
        }
    }

    #[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
    #[serde(rename_all = "kebab-case")]
    pub enum Priority {
        Urgent,
        NotUrgent,
        PrettyUrgent,
        VeryUrgent,
    }

    impl Default for Priority {
        fn default() -> Self {
            Priority::NotUrgent
        }
    }

    // Optional: user-friendly parsing & printing (CLI args, etc.)
    impl fmt::Display for Priority {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            // match JSON representation
            write!(
                f,
                "{}",
                serde_json::to_string(self).unwrap().trim_matches('"')
            )
        }
    }

    impl FromStr for Priority {
        type Err = String;
        fn from_str(s: &str) -> Result<Self, Self::Err> {
            let s = s.trim().to_ascii_lowercase();
            match s.as_str() {
                "not-urgent" | "not_urgent" | "noturgent" | "low" | "nu" => Ok(Priority::NotUrgent),
                "pretty-urgent" | "pretty_urgent" | "prettyurgent" | "medium" | "pu" => {
                    Ok(Priority::PrettyUrgent)
                }
                "urgent" | "high" | "u" => Ok(Priority::Urgent),
                "very-urgent" | "very_urgent" | "veryurgent" | "very-high" | "vh" | "vu" => {
                    Ok(Priority::VeryUrgent)
                }
                other => Err(format!("unknown priority: {other}")),
            }
        }
    }

    impl Default for FileModel {
        fn default() -> Self {
            Self {
                meta: Meta {
                    version: 1,
                    next_id: 1,
                },
                tasks: Vec::new(),
            }
        }
    }

    impl FileModel {
        pub fn next_id(&mut self) -> u64 {
            let id = self.meta.next_id;
            self.meta.next_id += 1;
            id
        }

        pub fn add_task(
            &mut self,
            title: impl Into<String>,
            tags: Vec<String>,
            priority: Option<Priority>,
            description: Option<String>,
        ) -> u64 {
            let task_id = self.next_id();
            self.tasks.push(Task {
                task_id,
                title: title.into(),
                description,
                tags,
                status: Status::InProgress,
                priority: priority.unwrap_or_default(),
            });
            task_id
        }

        pub fn finish_task(&mut self, id: u64) -> Option<&Task> {
            let t = self.tasks.iter_mut().find(|t| t.task_id == id)?;
            t.status = Status::Finished;
            Some(&*t)
        }

        pub fn delete_task(&mut self, id: u64) -> bool {
            let before = self.tasks.len();
            self.tasks.retain(|t| t.task_id != id);
            self.tasks.len() != before
        }
    }
}

pub mod store {
    use crate::model::FileModel;
    use directories::BaseDirs;
    use std::{
        fs, io,
        path::{Path, PathBuf},
        time::{SystemTime, UNIX_EPOCH},
    };

    fn task_file_path() -> io::Result<PathBuf> {
        let home = BaseDirs::new()
            .map(|b| b.home_dir().to_path_buf())
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no home directory"))?;

        let dir = home.join("tasker");
        fs::create_dir_all(&dir)?; // idempotent
        Ok(dir.join("task.json"))
    }

    type AnyError<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

    pub fn load_or_init() -> AnyError<(PathBuf, FileModel)> {
        let path = task_file_path()?;

        if !path.exists() {
            let model = FileModel::default();
            save_atomically(&path, &model)?;
            return Ok((path, model));
        }

        let contents = fs::read_to_string(&path)?;
        match serde_json::from_str::<FileModel>(&contents) {
            Ok(model) => Ok((path, model)),
            Err(parse_err) => {
                // Backup the bad file and reinitialize
                let bak = backup_path(&path);
                fs::rename(&path, &bak)?;
                eprintln!(
                    "task.json was invalid JSON ({parse_err}); backed up to {:?}",
                    bak
                );

                let model = FileModel::default();
                save_atomically(&path, &model)?;
                Ok((path, model))
            }
        }
    }

    pub fn save_atomically(path: &Path, model: &FileModel) -> AnyError<()> {
        let tmp = path.with_extension("json.tmp"); // same folder
        let pretty = serde_json::to_string_pretty(model)?;
        fs::write(&tmp, pretty)?;
        fs::rename(&tmp, path)?; // atomic on most filesystems
        Ok(())
    }

    fn backup_path(path: &Path) -> PathBuf {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("task.json");
        path.with_file_name(format!("{name}.bak-{ts}"))
    }
}
