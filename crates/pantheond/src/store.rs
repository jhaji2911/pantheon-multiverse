//! Persistence: the multiverse as JSON (laws, forms, history) plus each universe's matter
//! as raw bytes. Writes go to a temp file and are renamed into place, so a crash mid-save
//! never leaves a half-written world.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use cosmos::Multiverse;

pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn new(root: &Path) -> std::io::Result<Store> {
        fs::create_dir_all(root.join("tapes"))?;
        Ok(Store { root: root.to_path_buf() })
    }

    fn meta(&self) -> PathBuf {
        self.root.join("multiverse.json")
    }

    fn tapes(&self, id: u32) -> PathBuf {
        self.root.join("tapes").join(format!("{id}.bin"))
    }

    pub fn exists(&self) -> bool {
        self.meta().exists()
    }

    pub fn load(&self) -> Result<Multiverse, String> {
        let text = fs::read_to_string(self.meta()).map_err(|e| format!("read multiverse.json: {e}"))?;
        let mut m: Multiverse = serde_json::from_str(&text).map_err(|e| format!("parse multiverse.json: {e}"))?;
        for e in m.entries.iter_mut() {
            e.uni.backfill_milestones();
            let path = self.tapes(e.id);
            if let Ok(bytes) = fs::read(&path) {
                let want = e.uni.w * e.uni.h * e.uni.laws.tape_len;
                if bytes.len() != want {
                    return Err(format!("{} holds {} bytes, expected {want}", path.display(), bytes.len()));
                }
                e.uni.tapes = bytes;
                e.uni.rehash();
            } else if e.active {
                return Err(format!("active universe {} has no matter at {}", e.id, path.display()));
            }
        }
        Ok(m)
    }

    pub fn save(&self, m: &Multiverse) -> std::io::Result<()> {
        for e in &m.entries {
            if e.uni.tapes.is_empty() {
                let _ = fs::remove_file(self.tapes(e.id));
                continue;
            }
            // frozen universes never change after their last save
            if !e.active && self.tapes(e.id).exists() {
                continue;
            }
            atomic_write(&self.tapes(e.id), &e.uni.tapes)?;
        }
        let json = serde_json::to_vec(m).map_err(std::io::Error::other)?;
        atomic_write(&self.meta(), &json)
    }
}

fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    fs::rename(tmp, path)
}
