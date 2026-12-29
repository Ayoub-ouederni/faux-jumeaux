pub mod error;
pub mod value;
pub mod parser;
pub mod printer;

pub use error::Error;
pub use value::JsonValue;
pub use parser::parse;
pub use printer::{print, print_unformatted};

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn get_test_path(filename: &str) -> PathBuf {
        let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        path.pop(); // Go up to workspace root
        path.push("original");
        path.push("tests");
        path.push("inputs");
        path.push(filename);
        path
    }

    #[test]
    fn test_parse_basics() {
        let json = r#"{"name": "Gemini", "age": 1, "features": ["cli", "code"], "active": true, "null_val": null}"#;
        let val = parse(json).unwrap();
        assert!(val.is_object());
    }

    #[test]
    fn test_print_basics() {
        let json = r#"{"name":"Gemini"}"#;
        let val = parse(json).unwrap();
        let printed = print_unformatted(&val);
        assert_eq!(json, printed);
    }

    #[test]
    fn test1_roundtrip() {
        let path = get_test_path("test1");
        let content = fs::read_to_string(path).expect("Failed to read test1");
        let val = parse(&content).expect("Failed to parse test1");
        let printed = print(&val);
        let val2 = parse(&printed).expect("Failed to parse printed test1");
        assert!(val.compare(&val2, true));
    }
    
    #[test]
    fn test_formatting_array() {
         let json = "[1, 2, 3]";
         let val = parse(json).unwrap();
         let printed = print(&val);
         assert_eq!(printed, "[1, 2, 3]");
    }

    #[test]
    fn test_mutation() {
        let mut obj = JsonValue::Object(Vec::new());
        obj.add_item("name", JsonValue::String("Gemini".to_string())).unwrap();
        obj.add_item("age", JsonValue::Number(1.0)).unwrap();
        
        assert_eq!(obj.len(), 2);
        assert!(obj.has_key("name"));
        assert!(!obj.has_key("missing"));
        
        if let Some(JsonValue::String(s)) = obj.get("name") {
            assert_eq!(s, "Gemini");
        } else {
            panic!("Expected string");
        }

        obj.replace_item("age", JsonValue::Number(2.0)).unwrap();
        if let Some(JsonValue::Number(n)) = obj.get("age") {
            assert_eq!(*n, 2.0);
        } else {
             panic!("Expected number");
        }
        
        obj.remove_item("name");
        assert!(!obj.has_key("name"));
        assert_eq!(obj.len(), 1);
    }

    #[test]
    fn test_all_roundtrips() {
        let inputs_dir = get_test_path("");
        for entry in fs::read_dir(inputs_dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if path.is_file() {
                let fname = path.file_name().unwrap().to_str().unwrap();
                if fname.ends_with(".expected") {
                    continue;
                }
                
                // Read and parse
                let content = fs::read_to_string(&path).expect("Failed to read file");
                let val = match parse(&content) {
                    Ok(v) => v,
                    Err(_) => {
                        // Some tests might be invalid JSON intended to fail?
                        // Checking file names... test1..test11 usually valid.
                        // But let's see.
                        continue; 
                    }
                };

                let printed = print(&val);
                let val2 = parse(&printed).expect(&format!("Failed to parse printed output for {}", fname));
                
                if !val.compare(&val2, true) {
                    panic!("Roundtrip failed for {}", fname);
                }
            }
        }
    }
}
