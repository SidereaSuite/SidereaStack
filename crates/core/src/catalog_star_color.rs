//! Swift: `CatalogStarColor`, `CatalogStarColorProvider` and `CatalogStarColorRegistry`.

use std::sync::{Arc, PoisonError, RwLock};

/// A star of a color catalog: where it is (J2000, degrees) and the effective temperature its color corresponds to. What
/// the color calibration needs of a catalog and nothing more: it reads no files, the app hands it a provider (see
/// [`CatalogStarColorRegistry`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CatalogStarColor {
    pub right_ascension_degrees: f64,
    pub declination_degrees: f64,
    pub temperature_kelvin: f64,
}

/// Looks up the catalog stars with a known color in a cone: center right ascension and declination and radius, all in
/// degrees.
pub type CatalogStarColorProvider =
    Arc<dyn Fn(f64, f64, f64) -> Vec<CatalogStarColor> + Send + Sync>;

/// Holds the provider of catalog star colors that the app installs at startup. `stack-modules` and `stack-astrometry` do
/// not know each other; this small box in the core is where the two meet: the app sets the provider that the astrometry
/// crate makes, and the Color Calibration module reads it when it is applied.
///
/// Safe to use from any thread. [`CatalogStarColorRegistry::shared`] is the one the module reads; tests make their own
/// instances.
pub struct CatalogStarColorRegistry {
    current: RwLock<Option<CatalogStarColorProvider>>,
}

static SHARED: CatalogStarColorRegistry = CatalogStarColorRegistry::new();

impl CatalogStarColorRegistry {
    pub const fn new() -> CatalogStarColorRegistry {
        CatalogStarColorRegistry {
            current: RwLock::new(None),
        }
    }

    /// The registry the Color Calibration module reads.
    pub fn shared() -> &'static CatalogStarColorRegistry {
        &SHARED
    }

    /// The installed provider, `None` when none is installed (the color file could not be loaded, or the front end did not
    /// set one).
    pub fn provider(&self) -> Option<CatalogStarColorProvider> {
        self.current
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Installs `provider` (`None` removes the installed one).
    pub fn set(&self, provider: Option<CatalogStarColorProvider>) {
        *self.current.write().unwrap_or_else(PoisonError::into_inner) = provider;
    }

    /// Removes the installed provider.
    pub fn clear(&self) {
        self.set(None);
    }
}

impl Default for CatalogStarColorRegistry {
    fn default() -> CatalogStarColorRegistry {
        CatalogStarColorRegistry::new()
    }
}
