// SPDX-License-Identifier: AGPL-3.0-only
//! The one way to lock a `std::sync::Mutex`. A panic of another holder
//! does not stop the service: each value here is whole after each write.

use std::sync::{Mutex, MutexGuard, PoisonError};

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
