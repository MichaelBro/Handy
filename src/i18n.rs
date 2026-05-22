/// Initialize application locale by setting the global rust-i18n locale.
/// Truncates locale codes like "en-US" to "en" if that is what the translation files use.
pub fn init_i18n(locale: &str) {
    let clean_locale = locale.split('-').next().unwrap_or("en");
    rust_i18n::set_locale(clean_locale);
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::Path;

    fn flatten_json(
        prefix: &str,
        value: &serde_json::Value,
        flat_map: &mut BTreeMap<String, String>,
    ) {
        match value {
            serde_json::Value::Object(obj) => {
                for (key, val) in obj {
                    let new_prefix = if prefix.is_empty() {
                        key.clone()
                    } else {
                        format!("{}.{}", prefix, key)
                    };
                    flatten_json(&new_prefix, val, flat_map);
                }
            }
            serde_json::Value::String(s) => {
                // Replace {{var}} with %{var}
                let mut processed = s.clone();
                while let Some(start) = processed.find("{{") {
                    if let Some(end) = processed[start..].find("}}") {
                        let actual_end = start + end;
                        let var_name = &processed[start + 2..actual_end];
                        processed
                            .replace_range(start..actual_end + 2, &format!("%{{{}}}", var_name));
                    } else {
                        break;
                    }
                }
                flat_map.insert(prefix.to_string(), processed);
            }
            // If there are other types (numbers/bools), format them as strings
            other => {
                flat_map.insert(prefix.to_string(), other.to_string());
            }
        }
    }

    #[test]
    fn convert_all_translations() {
        // Source locales directory
        let source_dir = Path::new("../src/i18n/locales");
        // Destination locales directory
        let dest_dir = Path::new("locales");

        fs::create_dir_all(dest_dir).unwrap();

        let entries = fs::read_dir(source_dir).expect(
            "Failed to read source locales directory. Make sure you are in the workspace root.",
        );

        let mut count = 0;
        for entry in entries {
            let entry = entry.unwrap();
            let path = entry.path();
            if path.is_dir() {
                let lang = path.file_name().unwrap().to_str().unwrap();
                let translation_json_path = path.join("translation.json");

                if translation_json_path.exists() {
                    let content = fs::read_to_string(&translation_json_path)
                        .unwrap_or_else(|_| panic!("Failed to read {:?}", translation_json_path));
                    let root_val: serde_json::Value = serde_json::from_str(&content)
                        .unwrap_or_else(|_| panic!("Failed to parse JSON for {}", lang));

                    let mut flat_map = BTreeMap::new();
                    flatten_json("", &root_val, &mut flat_map);

                    // Map specific files if needed (e.g. zh-TW -> zh-tw or just zh-TW)
                    // rust-i18n matches files by exact name or lowercase, let's write with language code
                    let dest_file_path = dest_dir.join(format!("{}.json", lang));
                    let serialized = serde_json::to_string_pretty(&flat_map).unwrap();
                    fs::write(&dest_file_path, serialized)
                        .unwrap_or_else(|_| panic!("Failed to write to {:?}", dest_file_path));
                    println!("Converted translation file: {:?}", dest_file_path);
                    count += 1;
                }
            }
        }

        assert!(count > 0, "No translation files were found or converted.");
        println!("Successfully converted {} translation files.", count);
    }
}
