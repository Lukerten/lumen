use std::{
    fs,
    path::{Path, PathBuf},
};

use ical::{component::IcalComponent, value::IcalValue};

pub(crate) fn collect_ics_files(
    directory: &Path,
    files: &mut Vec<PathBuf>,
    warnings: &mut Vec<String>,
) -> Result<(), std::io::Error> {
    for entry in fs::read_dir(directory)? {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                warnings.push(format!("{}: {error}", directory.display()));
                continue;
            }
        };
        let path = entry.path();
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(error) => {
                warnings.push(format!("{}: {error}", path.display()));
                continue;
            }
        };

        if file_type.is_dir() {
            if let Err(error) = collect_ics_files(&path, files, warnings) {
                warnings.push(format!("{}: {error}", path.display()));
            }
        } else if file_type.is_file()
            && path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("ics"))
        {
            files.push(path);
        }
    }
    Ok(())
}

pub(crate) fn collect_direct_ics_files(directory: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
    let mut files = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_file()
            && path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("ics"))
        {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

pub(crate) fn property_text<'a>(component: &'a IcalComponent<'_>, name: &str) -> Option<&'a str> {
    component
        .props
        .iter()
        .find(|property| &*property.name == name)
        .and_then(|property| match &property.value {
            IcalValue::Text(text) => Some(text.0.as_ref()),
            _ => None,
        })
}
