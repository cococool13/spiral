use std::path::Path;

use serde_json::{json, Value};

pub fn load(resume_dir: &Path) -> Result<Value, String> {
    let file = resume_dir.join("resume.json");
    let temp = resume_dir.join("resume.json.tmp");
    let mut stored = read_json(&file)?;
    if stored.is_none() {
        stored = read_json(&temp)?;
        if stored.is_some() {
            std::fs::rename(&temp, &file).map_err(|err| {
                format!("Could not read the saved resume: {err}. The file was left in place.")
            })?;
        }
    }
    Ok(json!({ "stored": stored }))
}

fn read_json(path: &Path) -> Result<Option<Value>, String> {
    match std::fs::read(path) {
        Ok(bytes) => {
            let value: Value = serde_json::from_slice(&bytes).map_err(|_| {
                format!(
                    "Could not read the saved resume: {} is not valid JSON. The file was left in place.",
                    path.display()
                )
            })?;
            resume_proto::normalize_stored(value).map(Some)
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(format!(
            "Could not read the saved resume: {err}. The file was left in place."
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_is_an_empty_resume() {
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path();
        let value = load(dir).unwrap();
        assert!(value["stored"].is_null());
    }

    #[test]
    fn a_temp_file_is_recovered_and_corrupt_json_stays() {
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path();
        std::fs::write(
            dir.join("resume.json.tmp"),
            br#"{"doc":{"contact":{"name":"Ada"}}}"#,
        )
        .unwrap();
        let value = load(dir).unwrap();
        assert_eq!(value["stored"]["doc"]["contact"]["name"], "Ada");
        assert_eq!(value["stored"]["doc"]["headline"], "");
        assert!(dir.join("resume.json").is_file());
        std::fs::write(dir.join("resume.json"), b"not json").unwrap();
        let err = load(dir).unwrap_err();
        assert!(err.contains("left in place"), "{err}");
        assert!(std::fs::read(dir.join("resume.json")).unwrap() == b"not json");
    }
}
