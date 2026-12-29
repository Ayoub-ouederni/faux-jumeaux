mod parser;
mod printer;

pub fn parse(input: &str) -> Result<JsonValue> {
    parser::Parser::parse(input)
}

pub fn print(value: &JsonValue) -> String {
    printer::print_formatted(value)
}

pub fn print_unformatted(value: &JsonValue) -> String {
    printer::print_unformatted(value)
}

pub fn print_buffered(value: &JsonValue, buf: &mut String, formatted: bool) -> usize {
    printer::print_buffered(value, buf, formatted)
}

/// enum con le varianti dei tipi JSON
#[derive(Debug, Clone, PartialEq)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

impl std::fmt::Display for JsonValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", printer::print_unformatted(self))
    }
}

#[derive(Debug)]
pub enum Error {
    ParseError {
        position: usize,
        message: String,
    },
    IndexOutOfBounds {
        index: usize,
        length: usize,
    },
    KeyNotFound {
        key: String,
    },
    TypeError {
        expected: &'static str,
        found: &'static str,
    },
}

pub type Result<T> = std::result::Result<T, Error>;

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::ParseError { position, message } => {
                write!(f, "parse error at position {}: {}", position, message)
            }
            Error::IndexOutOfBounds { index, length } => {
                write!(f, "index out of bound at index {} length {}", index, length)
            }
            Error::KeyNotFound { key } => {
                write!(f, "key not found: {}", key)
            }
            Error::TypeError { expected, found } => {
                write!(f, "type error - expected {} - found {}", expected, found)
            }
        }
    }
}

impl JsonValue {
    pub fn create_int_array(arr: &[i64]) -> JsonValue {
        let mut values = Vec::new();
        for i in arr {
            let number = JsonValue::Number(*i as f64);
            values.push(number);
        }
        JsonValue::Array(values)
    }

    pub fn create_float_array(arr: &[f64]) -> JsonValue {
        let mut values = Vec::new();
        for i in arr {
            let number = JsonValue::Number(*i);
            values.push(number);
        }
        JsonValue::Array(values)
    }

    pub fn create_string_array(arr: &[&str]) -> JsonValue {
        let mut values = Vec::new();
        for s in arr {
            let number = JsonValue::String(s.to_string());
            values.push(number);
        }
        JsonValue::Array(values)
    }

    pub fn get_array_item(&self, idx: usize) -> Result<&JsonValue> {
        if let JsonValue::Array(arr) = self {
            let item = arr.get(idx);
            if let Some(item) = item {
                Ok(item)
            } else {
                Err(Error::IndexOutOfBounds {
                    index: idx,
                    length: arr.len(),
                })
            }
        } else {
            Err(Error::TypeError {
                expected: "array",
                found: self.type_name(),
            })
        }
    }

    pub fn get_array_size(&self) -> Result<usize> {
        if let JsonValue::Array(arr) = self {
            Ok(arr.len())
        } else {
            Err(Error::TypeError {
                expected: "array",
                found: self.type_name(),
            })
        }
    }

    pub fn get_object_item(&self, key: &str) -> Result<&JsonValue> {
        if let JsonValue::Object(obj) = self {
            for (k, v) in obj {
                if k == key {
                    return Ok(v);
                }
            }
            return Err(Error::KeyNotFound {
                key: key.to_string(),
            });
        }
        Err(Error::TypeError {
            expected: "object",
            found: self.type_name(),
        })
    }

    pub fn has_object_item(&self, key: &str) -> bool {
        self.get_object_item(key).is_ok()
    }

    pub fn add_item_to_array(&mut self, item: JsonValue) -> Result<()> {
        if let JsonValue::Array(arr) = self {
            arr.push(item);
            Ok(())
        } else {
            Err(Error::TypeError {
                expected: "array",
                found: self.type_name(),
            })
        }
    }

    pub fn add_item_to_object(&mut self, key: &str, item: JsonValue) -> Result<()> {
        if let JsonValue::Object(o) = self {
            o.push((key.to_string(), item));
            Ok(())
        } else {
            Err(Error::TypeError {
                expected: "object",
                found: self.type_name(),
            })
        }
    }

    pub fn detach_item_from_array(&mut self, i: usize) -> Result<JsonValue> {
        if let JsonValue::Array(arr) = self {
            if i >= arr.len() {
                return Err(Error::IndexOutOfBounds {
                    index: i,
                    length: arr.len(),
                });
            }
            Ok(arr.remove(i))
        } else {
            Err(Error::TypeError {
                expected: "array",
                found: self.type_name(),
            })
        }
    }

    pub fn detach_item_from_object(&mut self, key: &str) -> Result<JsonValue> {
        if let JsonValue::Object(obj) = self {
            let idx = obj
                .iter()
                .position(|(k, _)| k == key)
                .ok_or(Error::KeyNotFound {
                    key: key.to_string(),
                })?;
            let (_, value) = obj.remove(idx);
            Ok(value)
        } else {
            Err(Error::TypeError {
                expected: "object",
                found: self.type_name(),
            })
        }
    }

    pub fn replace_item_in_array(&mut self, i: usize, item: JsonValue) -> Result<()> {
        if let JsonValue::Array(arr) = self {
            if i >= arr.len() {
                return Err(Error::IndexOutOfBounds {
                    index: i,
                    length: arr.len(),
                });
            }
            arr[i] = item;
            Ok(())
        } else {
            Err(Error::TypeError {
                expected: "array",
                found: self.type_name(),
            })
        }
    }

    pub fn replace_item_in_object(&mut self, key: &str, item: JsonValue) -> Result<()> {
        if let JsonValue::Object(obj) = self {
            let idx = obj
                .iter()
                .position(|(k, _)| k == key)
                .ok_or(Error::KeyNotFound {
                    key: key.to_string(),
                })?;
            obj[idx] = (key.to_string(), item);
            Ok(())
        } else {
            Err(Error::TypeError {
                expected: "object",
                found: self.type_name(),
            })
        }
    }

    pub fn add_null_to_object(&mut self, key: &str) -> Result<()> {
        self.add_item_to_object(key, JsonValue::Null)
    }

    pub fn add_bool_to_object(&mut self, key: &str, b: bool) -> Result<()> {
        self.add_item_to_object(key, JsonValue::Bool(b))
    }

    pub fn add_number_to_object(&mut self, key: &str, n: f64) -> Result<()> {
        self.add_item_to_object(key, JsonValue::Number(n))
    }

    pub fn add_string_to_object(&mut self, key: &str, s: &str) -> Result<()> {
        self.add_item_to_object(key, JsonValue::String(s.to_string()))
    }

    pub fn as_bool(&self) -> Result<bool> {
        if let JsonValue::Bool(b) = self {
            Ok(*b)
        } else {
            Err(Error::TypeError {
                expected: "bool",
                found: self.type_name(),
            })
        }
    }

    pub fn as_number(&self) -> Result<f64> {
        if let JsonValue::Number(n) = self {
            Ok(*n)
        } else {
            Err(Error::TypeError {
                expected: "number",
                found: self.type_name(),
            })
        }
    }

    pub fn as_array(&self) -> Result<&Vec<JsonValue>> {
        if let JsonValue::Array(a) = self {
            Ok(a)
        } else {
            Err(Error::TypeError {
                expected: "array",
                found: self.type_name(),
            })
        }
    }

    pub fn as_array_mut(&mut self) -> Result<&mut Vec<JsonValue>> {
        if let JsonValue::Array(a) = self {
            Ok(a)
        } else {
            Err(Error::TypeError {
                expected: "array",
                found: self.type_name(),
            })
        }
    }

    pub fn as_object(&self) -> Result<&Vec<(String, JsonValue)>> {
        if let JsonValue::Object(a) = self {
            Ok(a)
        } else {
            Err(Error::TypeError {
                expected: "object",
                found: self.type_name(),
            })
        }
    }

    pub fn as_object_mut(&mut self) -> Result<&mut Vec<(String, JsonValue)>> {
        if let JsonValue::Object(a) = self {
            Ok(a)
        } else {
            Err(Error::TypeError {
                expected: "object",
                found: self.type_name(),
            })
        }
    }

    pub fn as_str(&self) -> Result<&str> {
        match self {
            JsonValue::String(s) => Ok(s),
            _ => Err(Error::TypeError {
                expected: "string",
                found: self.type_name(),
            }),
        }
    }

    fn type_name(&self) -> &'static str {
        match self {
            JsonValue::Null => "null",
            JsonValue::Bool(_) => "bool",
            JsonValue::Number(_) => "number",
            JsonValue::String(_) => "string",
            JsonValue::Array(_) => "array",
            JsonValue::Object(_) => "object",
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, JsonValue::Null)
    }

    pub fn is_bool(&self) -> bool {
        matches!(self, JsonValue::Bool(_))
    }

    pub fn is_number(&self) -> bool {
        matches!(self, JsonValue::Number(_))
    }

    pub fn is_string(&self) -> bool {
        matches!(self, JsonValue::String(_))
    }

    pub fn is_array(&self) -> bool {
        matches!(self, JsonValue::Array(_))
    }

    pub fn is_object(&self) -> bool {
        matches!(self, JsonValue::Object(_))
    }

    pub fn compare(&self, other: &JsonValue, case_sensitive: bool) -> bool {
        match (self, other) {
            // Tipo diverso -> false
            _ if std::mem::discriminant(self) != std::mem::discriminant(other) => false,

            // Null, Bool: tipo uguale e' sufficiente (i bool hanno lo stesso valore
            // se sono nello stesso variant: Bool(true) vs Bool(true))
            (JsonValue::Null, JsonValue::Null) => true,
            (JsonValue::Bool(a), JsonValue::Bool(b)) => a == b,

            // Numeri: confronto con epsilon relativo
            (JsonValue::Number(a), JsonValue::Number(b)) => {
                let max_val = a.abs().max(b.abs());
                (a - b).abs() <= max_val * f64::EPSILON
            }

            // Stringhe: confronto diretto
            (JsonValue::String(a), JsonValue::String(b)) => a == b,

            // Array: stessa lunghezza, elementi corrispondenti
            (JsonValue::Array(a), JsonValue::Array(b)) => {
                a.len() == b.len()
                    && a.iter()
                        .zip(b.iter())
                        .all(|(x, y)| x.compare(y, case_sensitive))
            }

            // Oggetti: bidirezionale (ogni chiave di A deve essere in B e viceversa)
            // Nota: questo e' O(n^2), come nel C originale
            (JsonValue::Object(a), JsonValue::Object(b)) => {
                fn find<'a>(
                    entries: &'a [(String, JsonValue)],
                    key: &str,
                    case_sensitive: bool,
                ) -> Option<&'a JsonValue> {
                    entries
                        .iter()
                        .find(|(k, _)| {
                            if case_sensitive {
                                k == key
                            } else {
                                k.eq_ignore_ascii_case(key)
                            }
                        })
                        .map(|(_, v)| v)
                }

                // Ogni entry di A deve essere in B con stesso valore
                a.iter().all(|(k, v)| {
                    find(b, k, case_sensitive).is_some_and(|bv| v.compare(bv, case_sensitive))
                })
                // E ogni entry di B deve essere in A con stesso valore
                && b.iter().all(|(k, v)| {
                    find(a, k, case_sensitive).is_some_and(|av| v.compare(av, case_sensitive))
                })
            }

            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_test_input(name: &str) -> String {
        let path = format!("../original/tests/inputs/{}", name);
        std::fs::read_to_string(&path).expect(&format!("failed to read {}", path))
    }

    #[test]
    fn parse_null() {
        assert_eq!(parse("null").unwrap(), JsonValue::Null);
    }
    #[test]
    fn parse_true() {
        assert_eq!(parse("true").unwrap(), JsonValue::Bool(true));
    }
    #[test]
    fn parse_false() {
        assert_eq!(parse("false").unwrap(), JsonValue::Bool(false));
    }
    #[test]
    fn parse_integer() {
        assert_eq!(parse("42").unwrap(), JsonValue::Number(42.0));
    }
    #[test]
    fn parse_float() {
        assert_eq!(parse("3.14").unwrap(), JsonValue::Number(3.14));
    }
    #[test]
    fn parse_negative() {
        assert_eq!(parse("-1").unwrap(), JsonValue::Number(-1.0));
    }
    #[test]
    fn parse_exponent() {
        assert_eq!(parse("1e10").unwrap(), JsonValue::Number(1e10));
    }
    #[test]
    fn parse_string() {
        assert_eq!(
            parse("\"hello\"").unwrap(),
            JsonValue::String("hello".into())
        );
    }
    #[test]
    fn parse_empty_string() {
        assert_eq!(parse("\"\"").unwrap(), JsonValue::String(String::new()));
    }
    #[test]
    fn parse_empty_array() {
        assert_eq!(parse("[]").unwrap(), JsonValue::Array(vec![]));
    }
    #[test]
    fn parse_empty_object() {
        assert_eq!(parse("{}").unwrap(), JsonValue::Object(vec![]));
    }

    #[test]
    fn parse_escaped_quote() {
        assert_eq!(parse(r#""a\"b""#).unwrap().as_str().unwrap(), "a\"b");
    }
    #[test]
    fn parse_escaped_backslash() {
        assert_eq!(parse(r#""a\\b""#).unwrap().as_str().unwrap(), "a\\b");
    }
    #[test]
    fn parse_escaped_slash() {
        assert_eq!(parse(r#""a\/b""#).unwrap().as_str().unwrap(), "a/b");
    }
    #[test]
    fn parse_escaped_controls() {
        let val = parse(r#""\b\f\n\r\t""#).unwrap();
        assert_eq!(val.as_str().unwrap(), "\x08\x0c\n\r\t");
    }
    #[test]
    fn parse_unicode_escape() {
        assert_eq!(parse(r#""\u0041""#).unwrap().as_str().unwrap(), "A");
    }
    #[test]
    fn parse_unicode_surrogate_pair() {
        // U+1F600 = \uD83D\uDE00 (emoji grinning face)
        assert_eq!(
            parse(r#""\uD83D\uDE00""#).unwrap().as_str().unwrap(),
            "\u{1F600}"
        );
    }
    #[test]
    fn parse_lone_low_surrogate_fails() {
        assert!(parse(r#""\uDC00""#).is_err());
    }
    #[test]
    fn parse_lone_high_surrogate_fails() {
        assert!(parse(r#""\uD800""#).is_err());
    }

    #[test]
    fn parse_with_bom() {
        let input = "\u{FEFF}{\"a\":1}";
        let value = parse(input).unwrap();
        assert!(value.is_object());
    }

    #[test]
    fn cve_2016_10749_buffer_overread_parse_string() {
        // Buffer over-read in parse_string: stringa non terminata con escape alla fine
        assert!(parse(r#""\""#).is_err()); // backslash + quote senza chiusura
        assert!(parse("\"\\").is_err()); // backslash alla fine
        assert!(parse(r#""\u"#).is_err()); // unicode escape incompleto
        assert!(parse(r#""\u00"#).is_err()); // unicode escape troppo corto
    }

    #[test]
    fn deep_nesting_rejected() {
        // Deep nesting oltre CJSON_NESTING_LIMIT (1000). Non e' una CVE specifica,
        // ma senza depth limit la ricorsione del parser causa stack overflow.
        let deep_array = "[".repeat(2000) + &"]".repeat(2000);
        assert!(parse(&deep_array).is_err()); // deve fallire, non crashare

        let deep_object = r#"{"a":"#.repeat(2000).to_string() + "1" + &"}".repeat(2000);
        assert!(parse(&deep_object).is_err());
    }

    #[test]
    fn cve_2019_1010239_null_deref_getobjectitem() {
        // GetObjectItemCaseSensitive su valore non-oggetto
        let val = parse("42").unwrap();
        assert!(val.get_object_item("key").is_err());
    }

    #[test]
    fn cve_2023_50471_null_deref_insertitem() {
        // NULL deref in cJSON_InsertItemInArray quando i parametri erano NULL.
        // In Rust: nessun NULL possibile; testiamo operazioni su array vuoto.
        let mut arr = JsonValue::Array(vec![]);
        assert!(arr.detach_item_from_array(0).is_err());
        assert!(arr.replace_item_in_array(0, JsonValue::Null).is_err());
    }

    #[test]
    fn cve_2018_1000215_large_input() {
        // Memory leak in ensure() quando realloc falliva — in Rust, Vec/RAII prevengono leak
        let big_string = format!("\"{}\"", "a".repeat(100_000));
        let val = parse(&big_string).unwrap();
        assert_eq!(val.as_str().unwrap().len(), 100_000);
    }

    #[test]
    fn infinity_prints_as_null() {
        // Input che produce Infinity in f64 — non e' una CVE specifica,
        // ma cJSON stampa "null" per Inf/NaN e noi replichiamo il comportamento
        let huge = format!("1e{}", 400);
        if let Ok(val) = parse(&huge) {
            let printed = print_unformatted(&val);
            assert_eq!(printed, "null");
        }
    }

    #[test]
    fn cve_2016_4303_heap_overflow_utf16() {
        // Heap buffer overflow in parse_string: carattere non-hex in \uXXXX
        // Nel C, sscanf incrementava il puntatore di 4 indipendentemente dal risultato
        assert!(parse(r#""\u00GG""#).is_err()); // non-hex chars
        assert!(parse(r#""\uZZZZ""#).is_err()); // tutto non-hex
        // Surrogate pair con seconda meta' invalida
        assert!(parse(r#""\uD800\u00GG""#).is_err());
    }

    #[test]
    fn cve_2018_1000216_double_free_print() {
        // Double free in print_value nel C quando valuestring era NULL per cJSON_Raw.
        // In Rust: ownership impedisce double free. Testiamo che il printer
        // gestisca correttamente tutti i tipi senza panic.
        let values = vec![
            JsonValue::Null,
            JsonValue::Bool(true),
            JsonValue::Number(0.0),
            JsonValue::String(String::new()),
            JsonValue::Array(vec![]),
            JsonValue::Object(vec![]),
        ];
        for v in &values {
            let _ = print(v);
            let _ = print_unformatted(v);
        }
    }

    #[test]
    fn cve_2018_1000217_use_after_free_add_item() {
        // Use-after-free in add_item_to_object nel C: se la chiave era un alias
        // del campo string dell'item, strdup leggeva memoria liberata.
        // In Rust: ownership transfer impedisce aliasing. Testiamo che
        // add_item_to_object con chiave duplicata funzioni correttamente.
        let mut obj = JsonValue::Object(vec![]);
        obj.add_string_to_object("key", "value1").unwrap();
        obj.add_string_to_object("key", "value2").unwrap(); // stessa chiave, nessun crash
        // Entrambe le entry esistono (come cJSON, non sovrascrive)
        assert_eq!(obj.as_object().unwrap().len(), 2);
    }

    #[test]
    fn cve_2023_26819_parse_number_stack_overflow() {
        // Stack buffer overflow in parse_number: il C usava un buffer fisso di 64 byte.
        // In Rust: String dinamica, nessun buffer fisso. Deve non crashare.
        let huge_number = "9".repeat(500); // 500 cifre, overflow a infinity → rifiutato
        let _ = parse(&huge_number); // may return Err (out of range), must not crash

        // Numero grande ma nel range f64
        let big_number = "9".repeat(100); // 9.999...e99, entro f64 range
        let val = parse(&big_number).unwrap();
        assert!(val.is_number());

        // Numero con esponente lungo
        let long_exp = format!("1e{}", "9".repeat(100));
        // Puo' parsare o fallire, ma non deve crashare
        let _ = parse(&long_exp);
    }

    #[test]
    fn cve_2023_50472_setvaluestring_null() {
        // NULL deref in cJSON_SetValuestring quando l'oggetto era NULL.
        // In Rust: non esiste SetValuestring. La modifica avviene tramite
        // replace_item_in_object che richiede &mut self (non puo' essere NULL).
        // Testiamo che replace su non-oggetto restituisca Err, non panic.
        let mut val = JsonValue::Number(42.0);
        assert!(val
            .replace_item_in_object("key", JsonValue::String("new".into()))
            .is_err());
    }

    #[test]
    fn cve_2023_53154_parse_with_length() {
        // Heap buffer over-read via cJSON_ParseWithLength: il parser non rispettava
        // il limite di lunghezza. In Rust: parse_with_length usa una slice troncata.
        use crate::parser::Parser;
        let input = b"{\"key\": \"value\"} trailing garbage";
        // Parsa solo i primi 16 byte
        let val = Parser::parse_with_length(input, 16).unwrap();
        assert!(val.is_object());
    }

    #[test]
    fn cve_2024_31755_setvaluestring_null_param() {
        // NULL deref in cJSON_SetValuestring con parametro valuestring NULL.
        // In Rust: non si puo' passare NULL. I metodi prendono &str che non puo'
        // essere null. Testiamo che add_string_to_object con stringa vuota funzioni.
        let mut obj = JsonValue::Object(vec![]);
        obj.add_string_to_object("key", "").unwrap();
        assert_eq!(obj.get_object_item("key").unwrap().as_str().unwrap(), "");
    }

    // Nota: CVE-2019-11834 e CVE-2019-11835 sono in cJSON_Minify(), funzione non portata.
    // Il pattern (OOB access per mancanza di bounds checking) e' comunque prevenuto
    // dal bounds checking automatico di Rust su slice e Vec.

    #[test]
    fn invalid_json_rejected() {
        // Vari input invalidi
        assert!(parse("").is_err());
        assert!(parse("   ").is_err());
        assert!(parse("{").is_err());
        assert!(parse("[1,]").is_err()); // trailing comma
        assert!(parse("{\"a\":}").is_err()); // valore mancante
        assert!(parse("{'a':1}").is_err()); // single quotes
        assert!(parse("undefined").is_err());
        assert!(parse("NaN").is_err());
    }

    #[test]
    fn reject_unquoted_object_keys() {
        // Regression: il fuzzer ha trovato che parse_string() non verificava
        // la presenza di `"` iniziale, accettando chiavi senza virgolette.
        // Input: {\nnonclick": ""} veniva parsato con chiave "onclick" (troncata).
        assert!(parse("{\nnonclick\": \"\",\"onclick\": \"Cl)\"}").is_err());
        assert!(parse("{foo: 1}").is_err());
        assert!(parse("{true: 1}").is_err());
    }

    #[test]
    fn reject_unicode_escape_with_plus_sign() {
        // Regression: from_str_radix accetta prefisso '+', quindi \u+77d
        // veniva parsato come \u077d. Il JSON spec richiede esattamente 4 cifre hex.
        assert!(parse(r#""\u+77d""#).is_err());
        assert!(parse(r#""\u-77d""#).is_err());
        // Valid escapes still work
        assert!(parse(r#""\u077d""#).is_ok());
        assert!(parse(r#""\u0041""#).is_ok()); // 'A'
    }

    #[test]
    fn format_g_large_integer_precision() {
        // Regression FINDING-3: format_g deve produrre le stesse ultime cifre
        // di C sprintf("%1.15g"), non arrotondare prematuramente.
        let val = parse("66666666666666666").unwrap();
        assert_eq!(print_unformatted(&val), "66666666666666664");
        let val = parse("44444444444444444").unwrap();
        assert_eq!(print_unformatted(&val), "44444444444444448");
    }

    #[test]
    fn format_g_small_decimal() {
        // Regression FINDING-4: (exp + 1) as usize wrappava per esponenti negativi,
        // producendo output errato per numeri piccoli in notazione fissa.
        let val = parse("0.0015").unwrap();
        assert_eq!(print_unformatted(&val), "0.0015");
        let val = parse("0.00042").unwrap();
        assert_eq!(print_unformatted(&val), "0.00042");
    }

    #[test]
    fn reject_overflow_to_infinity() {
        // Regression FINDING-6: 9E999 parses to f64::INFINITY, which prints
        // as "null" but reparses as Null — roundtrip fails. Reject at parse.
        assert!(parse("9E999").is_err());
        assert!(parse("-1e309").is_err());
        assert!(parse("1e308").is_ok()); // within f64 range
    }

    #[test]
    fn test6_html_not_json() {
        let input = read_test_input("test6");
        assert!(parse(&input).is_err());
    }

    #[test]
    fn roundtrip_all_test_files() {
        for i in 1..=11 {
            if i == 6 {
                continue;
            } // test6 e' HTML invalido
            let input = read_test_input(&format!("test{}", i));
            let value = parse(&input).expect(&format!("test{} should parse", i));
            let compact = print_unformatted(&value);
            let reparsed = parse(&compact).expect(&format!("test{} should reparse", i));
            assert_eq!(value, reparsed, "test{} round-trip failed", i);
        }
    }

    #[test]
    fn create_and_query_object() {
        let mut obj = JsonValue::Object(Vec::new());
        obj.add_string_to_object("name", "cJSON").unwrap();
        obj.add_number_to_object("version", 1.0).unwrap();
        obj.add_bool_to_object("awesome", true).unwrap();

        assert_eq!(
            obj.get_object_item("name").unwrap().as_str().unwrap(),
            "cJSON"
        );
        assert_eq!(
            obj.get_object_item("version").unwrap().as_number().unwrap(),
            1.0
        );
        assert_eq!(
            obj.get_object_item("awesome").unwrap().as_bool().unwrap(),
            true
        );
    }

    #[test]
    fn create_and_query_array() {
        let mut arr = JsonValue::create_float_array(&Vec::new());
        arr.add_item_to_array(JsonValue::Number(1.0)).unwrap();
        arr.add_item_to_array(JsonValue::Number(2.0)).unwrap();
        arr.add_item_to_array(JsonValue::Number(3.0)).unwrap();

        assert_eq!(arr.get_array_size().unwrap(), 3);
        assert_eq!(arr.get_array_item(1).unwrap().as_number().unwrap(), 2.0);
    }

    #[test]
    fn test_files_expected_output() {
        for i in 1..=11 {
            if i == 6 {
                continue;
            } // HTML invalido, no .expected                                                                                           
            let input = read_test_input(&format!("test{}", i));
            let value = parse(&input).expect(&format!("test{} should parse", i));
            let formatted = print(&value);
            let expected = read_test_input(&format!("test{}.expected", i));
            assert_eq!(formatted, expected, "test{} formatted output mismatch", i);
        }
    }
}
