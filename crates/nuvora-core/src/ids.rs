//! Identifiants et dates, écrits comme le fait la version Swift.

use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use uuid::Uuid;

/// Identifiant d'un élément, d'un lien, d'un canvas ou d'un dossier.
///
/// Swift écrit les `UUID` en majuscules (`uuidString`) : on fait pareil pour que les fichiers restent
/// identiques, et on accepte les deux casses à la lecture.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(type = "string"))]
pub struct Id(Uuid);

impl Id {
    /// Nouvel identifiant aléatoire
    pub fn new() -> Self {
        Id(Uuid::new_v4())
    }

    /// Forme écrite dans les fichiers : `8C1F…-…` en majuscules
    pub fn uuid_string(&self) -> String {
        self.0.hyphenated().encode_upper(&mut Uuid::encode_buffer()).to_owned()
    }
}

impl Default for Id {
    fn default() -> Self {
        Id::new()
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.uuid_string())
    }
}

impl fmt::Debug for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.uuid_string())
    }
}

impl FromStr for Id {
    type Err = uuid::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Uuid::parse_str(s).map(Id)
    }
}

impl Serialize for Id {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.uuid_string())
    }
}

impl<'de> Deserialize<'de> for Id {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

/// Date d'un fichier Nuvora.
///
/// `JSONDecoder.dateDecodingStrategy = .iso8601` de Swift **refuse les fractions de seconde** : on écrit
/// donc toujours à la seconde (`2026-11-30T20:51:43Z`), sinon l'app Swift ne relirait plus le fichier.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(type = "string"))]
pub struct Timestamp(DateTime<Utc>);

impl Timestamp {
    /// Maintenant, arrondi à la seconde
    pub fn now() -> Self {
        Self::from_datetime(Utc::now())
    }

    pub fn from_datetime(date: DateTime<Utc>) -> Self {
        let seconds = date.timestamp();
        Timestamp(DateTime::from_timestamp(seconds, 0).unwrap_or(date))
    }

    pub fn datetime(&self) -> DateTime<Utc> {
        self.0
    }

    pub fn iso8601(&self) -> String {
        self.0.to_rfc3339_opts(SecondsFormat::Secs, true)
    }
}

impl Default for Timestamp {
    fn default() -> Self {
        Timestamp::now()
    }
}

impl Serialize for Timestamp {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.iso8601())
    }
}

impl<'de> Deserialize<'de> for Timestamp {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        DateTime::parse_from_rfc3339(&text)
            .map(|d| Timestamp::from_datetime(d.with_timezone(&Utc)))
            .map_err(serde::de::Error::custom)
    }
}
