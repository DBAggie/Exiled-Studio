//! PoE1-only import content (plan gate 3c: PoE1-only names live in a
//! `poe1` module): PoB's custom modifier lines read as its PoE1 parser
//! reads them ([`custom`], ADR-015 Amendment 2); older item wordings read
//! through the reviewed rewording table ([`reword`], ADR-015 Amendment 3);
//! stat families the game numbers under one text ([`numbered`]: a Putrid
//! Seed's anointments).

pub mod custom;
pub mod numbered;
pub mod reword;
