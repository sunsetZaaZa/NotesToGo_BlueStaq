use std::{env, fmt, net::SocketAddr};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Config {
    pub bind: SocketAddr,
    pub docs_enabled: bool,
    pub production: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ConfigError(&'static str);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|key| match env::var(key) {
            Ok(value) => Ok(Some(value)),
            Err(env::VarError::NotPresent) => Ok(None),
            Err(env::VarError::NotUnicode(_)) => Err(ConfigError("invalid environment encoding")),
        })
    }

    fn from_lookup(
        get: impl Fn(&str) -> Result<Option<String>, ConfigError>,
    ) -> Result<Self, ConfigError> {
        let production = match get("NOTES_ENV")?.as_deref() {
            Some("development") => false,
            Some("production") => true,
            _ => return Err(ConfigError("NOTES_ENV must be development or production")),
        };
        let bind: SocketAddr = get("NOTES_BIND")?
            .unwrap_or_else(|| "127.0.0.1:8080".to_owned())
            .parse()
            .map_err(|_| ConfigError("NOTES_BIND must be an IP address and port"))?;
        if bind.port() == 0 {
            return Err(ConfigError("NOTES_BIND port must be nonzero"));
        }
        let allow_non_loopback = match get("NOTES_ALLOW_NON_LOOPBACK")?.as_deref() {
            None | Some("false") => false,
            Some("true") => true,
            _ => return Err(ConfigError("NOTES_ALLOW_NON_LOOPBACK must be true or false")),
        };
        if !bind.ip().is_loopback() && !allow_non_loopback {
            return Err(ConfigError("non-loopback bind requires explicit private-network opt-in"));
        }
        let docs_enabled = match get("NOTES_DOCS_ENABLED")?.as_deref() {
            None | Some("false") => false,
            Some("true") => true,
            _ => return Err(ConfigError("NOTES_DOCS_ENABLED must be true or false")),
        };
        if production {
            if docs_enabled {
                return Err(ConfigError("production API documentation must be disabled"));
            }
            if get("NOTES_OIDC_DEV_TRANSPORT")?.is_some() {
                return Err(ConfigError("development OIDC transport forbidden in production"));
            }
        }
        Ok(Self { bind, docs_enabled, production })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(values: &[(&str, &str)]) -> Result<Config, ConfigError> {
        Config::from_lookup(|key| {
            Ok(values
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| (*v).to_owned()))
        })
    }

    #[test]
    fn explicit_development_and_loopback_default() {
        assert!(config(&[]).is_err());
        assert!(config(&[("NOTES_ENV", "production")]).unwrap().production);
        assert_eq!(
            config(&[("NOTES_ENV", "development")]).unwrap().bind,
            "127.0.0.1:8080".parse().unwrap()
        );
    }

    #[test]
    fn production_rejects_development_switches() {
        assert!(config(&[("NOTES_ENV", "production"), ("NOTES_DOCS_ENABLED", "true")]).is_err());
        assert!(config(&[("NOTES_ENV", "production"), ("NOTES_OIDC_DEV_TRANSPORT", "http://rauthy:8080/auth/v1/")]).is_err());
        assert!(config(&[("NOTES_ENV", "production"), ("NOTES_BIND", "0.0.0.0:8080")]).is_err());
    }

    #[test]
    fn documentation_requires_explicit_opt_in() {
        assert!(!config(&[("NOTES_ENV", "development")]).unwrap().docs_enabled);
        assert!(config(&[("NOTES_ENV", "development"), ("NOTES_DOCS_ENABLED", "true")]).unwrap().docs_enabled);
        assert!(config(&[("NOTES_ENV", "development"), ("NOTES_DOCS_ENABLED", "yes")]).is_err());
    }

    #[test]
    fn rejects_bad_bind_and_unsafe_default() {
        for bind in ["not-an-address", "127.0.0.1:0", "0.0.0.0:8080", "[::]:8080"] {
            assert!(config(&[("NOTES_ENV", "development"), ("NOTES_BIND", bind)]).is_err());
        }
        assert!(config(&[
            ("NOTES_ENV", "development"),
            ("NOTES_ALLOW_NON_LOOPBACK", "yes")
        ])
        .is_err());
    }

    #[test]
    fn container_opt_in_and_ipv6_loopback() {
        assert!(config(&[
            ("NOTES_ENV", "development"),
            ("NOTES_BIND", "0.0.0.0:8080"),
            ("NOTES_ALLOW_NON_LOOPBACK", "true")
        ])
        .is_ok());
        assert!(config(&[("NOTES_ENV", "development"), ("NOTES_BIND", "[::1]:8080")]).is_ok());
    }
}
