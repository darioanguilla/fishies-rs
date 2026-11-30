use fishies::View;

#[derive(Debug, Clone)]
pub struct Params {
    pub object: Option<String>,
    pub date: Option<String>,
    pub view: View,
    pub stats: bool,
    pub debug: bool,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            object: None,
            date: None,
            view: View::Ascii,
            stats: false,
            debug: false,
        }
    }
}

impl Params {
    pub fn parse(query: &str) -> Self {
        let mut params = Self::default();

        for pair in query.trim_start_matches('?').split('&') {
            let mut parts = pair.splitn(2, '=');
            let key = parts.next().unwrap_or("");
            let value = parts.next().unwrap_or("");

            match key {
                "object" => {
                    if !value.is_empty() {
                        params.object = Some(value.to_string());
                    }
                }
                "date" => {
                    if !value.is_empty() {
                        params.date = Some(value.to_string());
                    }
                }
                "view" => {
                    params.view = match value {
                        "ansi" => View::Ansi,
                        "graphics" => View::Graphics,
                        _ => View::Ascii,
                    };
                }
                "stats" => {
                    params.stats = value == "1" || value.is_empty();
                }
                "debug" => {
                    params.debug = value == "1" || value.is_empty();
                }
                _ => {}
            }
        }

        params
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_query() {
        let p = Params::parse("");
        assert!(p.object.is_none());
        assert!(p.date.is_none());
        assert!(matches!(p.view, View::Ascii));
        assert!(!p.stats);
        assert!(!p.debug);
    }

    #[test]
    fn object_param() {
        let p = Params::parse("?object=shark");
        assert_eq!(p.object.as_deref(), Some("shark"));
    }

    #[test]
    fn date_param() {
        let p = Params::parse("?date=12-25");
        assert_eq!(p.date.as_deref(), Some("12-25"));
    }

    #[test]
    fn view_ascii() {
        let p = Params::parse("?view=ascii");
        assert!(matches!(p.view, View::Ascii));
    }

    #[test]
    fn view_ansi() {
        let p = Params::parse("?view=ansi");
        assert!(matches!(p.view, View::Ansi));
    }

    #[test]
    fn view_graphics() {
        let p = Params::parse("?view=graphics");
        assert!(matches!(p.view, View::Graphics));
    }

    #[test]
    fn stats_flag() {
        let p = Params::parse("?stats=1");
        assert!(p.stats);

        let p = Params::parse("?stats");
        assert!(p.stats);

        let p = Params::parse("?stats=0");
        assert!(!p.stats);
    }

    #[test]
    fn debug_flag() {
        let p = Params::parse("?debug=1");
        assert!(p.debug);

        let p = Params::parse("?debug");
        assert!(p.debug);
    }

    #[test]
    fn multiple_params() {
        let p = Params::parse("?object=whale&view=ansi&stats=1&debug=1&date=2025-12-24");
        assert_eq!(p.object.as_deref(), Some("whale"));
        assert_eq!(p.date.as_deref(), Some("2025-12-24"));
        assert!(matches!(p.view, View::Ansi));
        assert!(p.stats);
        assert!(p.debug);
    }
}
