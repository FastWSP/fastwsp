//! `socket`: the programmer interface; zero-feedback programmer (B = 0); budgeted programmer (B > 0); recipe programmer; reader programmer with controls; healthy-network control.
//!
//! Planned capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - SOCKET-PROGRAMMER the programmer interface: `socket::Programmer`
//! - SOCKET-ZERO-FEEDBACK zero-feedback programmer (B = 0): `socket::once`
//! - SOCKET-BUDGETED budgeted programmer (B > 0): `socket::budgeted`
//! - SOCKET-RECIPE recipe programmer: `socket::recipe`
//! - SOCKET-READER reader programmer with controls: `socket::reader`
//! - SOCKET-HEALTHY healthy-network control: `socket::healthy`
//!
//! Nothing here is implemented yet.
