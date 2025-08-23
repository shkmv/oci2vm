use std::fmt::{Display, Formatter};

use anyhow::{bail, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageRef {
    pub registry: String,
    pub namespace: String,
    pub name: String,
    pub tag: String,
    pub platform: String, // e.g., linux/amd64
}

impl ImageRef {
    pub fn parse(input: &str, platform: &str) -> Result<Self> {
        let platform = validate_platform(platform)?;
        let (ref_part, tag) = split_tag(input)?;

        // If registry present (contains '/'), decide registry vs namespace/name
        // Cases:
        // - "nginx" => docker.io/library/nginx:latest
        // - "nginx:alpine" => docker.io/library/nginx:alpine
        // - "ghcr.io/user/app:tag" as is

        let parts: Vec<&str> = ref_part.split('/').collect();
        let (registry, namespace, name) = match parts.as_slice() {
            // short name
            [name] => (
                "docker.io".to_string(),
                "library".to_string(),
                (*name).to_string(),
            ),
            // registry + name (rare) -> treat as registry + library/name
            [reg, name] if looks_like_registry(reg) => (
                (*reg).to_string(),
                "library".to_string(),
                (*name).to_string(),
            ),
            // namespace/name -> docker.io/<ns>/<name>
            [ns, name] => (
                "docker.io".to_string(),
                (*ns).to_string(),
                (*name).to_string(),
            ),
            // registry/namespace/name
            [reg, ns, name] => ((*reg).to_string(), (*ns).to_string(), (*name).to_string()),
            _ => bail!("Invalid image reference: {input}"),
        };

        Ok(Self {
            registry,
            namespace,
            name,
            tag,
            platform,
        })
    }

    pub fn to_full(&self) -> String {
        format!(
            "{}/{}/{}:{}",
            self.registry, self.namespace, self.name, self.tag
        )
    }
}

fn looks_like_registry(s: &str) -> bool {
    s.contains('.') || s.contains(':')
}

fn split_tag(input: &str) -> Result<(&str, String)> {
    if let Some(idx) = input.rfind(':') {
        let (left, right) = input.split_at(idx);
        let tag = &right[1..];
        if tag.is_empty() {
            bail!("Empty tag in reference: {input}");
        }
        Ok((left, tag.to_string()))
    } else {
        Ok((input, "latest".to_string()))
    }
}

fn validate_platform(p: &str) -> Result<String> {
    // linux/amd64 or linux/arm64 only for v0.1
    let parts: Vec<&str> = p.split('/').collect();
    if parts.len() != 2 || parts[0] != "linux" {
        bail!("Unsupported platform '{p}'. Use linux/amd64 or linux/arm64.");
    }
    let arch = parts[1];
    match arch {
        "amd64" | "arm64" => Ok(format!("linux/{arch}")),
        _ => bail!("Unsupported architecture '{arch}'. Use amd64 or arm64."),
    }
}

impl Display for ImageRef {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.to_full())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_short_latest() {
        let r = ImageRef::parse("nginx", "linux/amd64").unwrap();
        assert_eq!(r.to_full(), "docker.io/library/nginx:latest");
        assert_eq!(r.platform, "linux/amd64");
    }

    #[test]
    fn parse_short_tag() {
        let r = ImageRef::parse("nginx:alpine", "linux/arm64").unwrap();
        assert_eq!(r.to_full(), "docker.io/library/nginx:alpine");
        assert_eq!(r.platform, "linux/arm64");
    }

    #[test]
    fn parse_full_ghcr() {
        let r = ImageRef::parse("ghcr.io/user/app:tag", "linux/amd64").unwrap();
        assert_eq!(r.to_full(), "ghcr.io/user/app:tag");
    }

    #[test]
    fn bad_platform() {
        assert!(ImageRef::parse("nginx", "darwin/amd64").is_err());
        assert!(ImageRef::parse("nginx", "linux/ppc64").is_err());
    }
}
