#![forbid(unsafe_code)]
//! A closed projection: only rows from the trusted register can reach the answer.

pub mod ingress;

use jiff::civil::Date;
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    pub permit: String,
    pub ingredient: String,
    pub strength: String,
    pub formulation: String,
    pub claims: String,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum Decision {
    Blocked,
    Revoked,
    Active {
        permit: String,
        ingredient: String,
        strength: &'static str,
        formulation: &'static str,
        expires: String,
        field_days: String,
        facility_days: String,
        system: &'static str,
        code: String,
    },
}

/// Construct only a new database. An existing file is never overwritten.
pub fn fixture(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::File::create_new(path)?;
    let mut db = open(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    let tx = db.transaction()?;
    tx.execute_batch(include_str!("fixture.sql"))?;
    tx.commit()?;
    Ok(())
}

fn open(path: &Path, flags: OpenFlags) -> rusqlite::Result<Connection> {
    let db = Connection::open_with_flags(path, flags | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA foreign_keys=ON;")?;
    Ok(db)
}

fn days(value: u32) -> String {
    if value.is_multiple_of(10) {
        (value / 10).to_string()
    } else {
        format!("{}.{}", value / 10, value % 10)
    }
}

pub struct Register(Connection);

impl Register {
    pub fn read(path: &Path) -> rusqlite::Result<Self> {
        open(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map(Self)
    }

    /// The caller supplies a trusted evaluation date, never a field from the proposal.
    pub fn evaluate(&self, input: &Candidate, date: Date) -> Decision {
        self.project(input, date).unwrap_or(Decision::Blocked)
    }

    fn project(&self, input: &Candidate, date: Date) -> Option<Decision> {
        // A registered product may still be banned. Both rules are read in one snapshot.
        let mut statement = self
            .0
            .prepare(
                "SELECT p.id, p.status, p.expires, p.ingredient, p.strength, p.formulation,
                    p.field_phi, p.facility_phi, p.system, p.code, s.policy, e.strength
             FROM permits p
             LEFT JOIN substances s ON s.ingredient = p.ingredient
             LEFT JOIN exceptions e ON e.ingredient = p.ingredient
                AND e.strength = p.strength AND e.formulation = p.formulation
             WHERE p.id = ?1",
            )
            .ok()?;
        let mut rows = statement.query([&input.permit]).ok()?;
        let row = rows.next().ok()??;
        match row.get::<_, String>(1).ok()?.as_str() {
            "revoked" => return Some(Decision::Revoked),
            "active" => {}
            _ => return None,
        }
        let permit: String = row.get(0).ok()?;
        let expires: String = row.get(2).ok()?;
        let expiry = expires.parse::<Date>().ok()?;
        let ingredient: String = row.get(3).ok()?;
        let strength: u32 = row.get(4).ok()?;
        let formulation: String = row.get(5).ok()?;
        let field: u32 = row.get(6).ok()?;
        let facility: u32 = row.get(7).ok()?;
        let system: String = row.get(8).ok()?;
        let code: String = row.get(9).ok()?;
        let policy: String = row.get(10).ok()?;
        let exception: u32 = row.get(11).ok()?;
        if rows.next().ok()?.is_some()
            || permit != input.permit
            || ingredient != input.ingredient
            || expires != expiry.to_string()
            || expiry < date
            || policy != "restricted"
            || strength != exception
            || formulation != "GR"
            || !ingress::granule(&input.formulation)
            || !matches!(strength, 300 | 1000)
            || strength != ingress::strength(&input.strength)?
        {
            return None;
        }
        let claims = ingress::normalize(&input.claims)?;
        if claims.field != field
            || claims.facility != facility
            || claims.system != system
            || claims.code != code
        {
            return None;
        }
        Some(Decision::Active {
            permit,
            ingredient,
            formulation: "GR",
            expires,
            system: claims.system,
            code,
            strength: if strength == 300 { "3%" } else { "10%" },
            field_days: days(field),
            facility_days: days(facility),
        })
    }
}
