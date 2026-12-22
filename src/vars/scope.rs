#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    All,
    Runtime,
    Environment,
    Collection,
    Globals,
    Vault,
}

pub const RUNTIME_LAYER: &str = "runtime";
pub const SAVED_ENVIRONMENT: &str = "saved:env";
pub const SAVED_COLLECTION: &str = "saved:collection";
pub const SAVED_GLOBALS: &str = "saved:globals";
pub const VAULT_LAYER: &str = "vault";
pub const VAULT_PREFIX: &str = "vault:";
pub const GLOBALS_LAYER: &str = "globals";
pub const COLLECTION_LAYER: &str = "collection";
const ENVIRONMENT_PREFIX: &str = "env:";

impl Scope {
    pub const STORED: [Scope; 4] = [
        Scope::Runtime,
        Scope::Environment,
        Scope::Collection,
        Scope::Globals,
    ];

    pub fn named(name: &str) -> Scope {
        match name {
            "runtime" => Scope::Runtime,
            "environment" => Scope::Environment,
            "collection" => Scope::Collection,
            "globals" => Scope::Globals,
            "vault" => Scope::Vault,
            _ => Scope::All,
        }
    }

    pub fn stored_in(layer: &str) -> Option<Scope> {
        Scope::STORED
            .into_iter()
            .find(|scope| scope.layer() == Some(layer))
    }

    pub fn layer(self) -> Option<&'static str> {
        match self {
            Scope::All => None,
            Scope::Runtime => Some(RUNTIME_LAYER),
            Scope::Environment => Some(SAVED_ENVIRONMENT),
            Scope::Collection => Some(SAVED_COLLECTION),
            Scope::Globals => Some(SAVED_GLOBALS),
            Scope::Vault => Some(VAULT_LAYER),
        }
    }

    pub fn contains(self, layer: &str) -> bool {
        match self {
            Scope::All => layer != VAULT_LAYER,
            Scope::Environment => {
                layer == SAVED_ENVIRONMENT
                    || layer == RUNTIME_LAYER
                    || layer.starts_with(ENVIRONMENT_PREFIX)
            }
            Scope::Collection => layer == SAVED_COLLECTION || layer == COLLECTION_LAYER,
            Scope::Globals => layer == SAVED_GLOBALS || layer == GLOBALS_LAYER,
            Scope::Runtime | Scope::Vault => self.layer() == Some(layer),
        }
    }
}
