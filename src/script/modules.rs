const LODASH: &str = include_str!("js/vendor/lodash.js");
const CRYPTO_JS: &str = include_str!("js/vendor/crypto-js.js");
const MOMENT: &str = include_str!("js/vendor/moment.js");

pub const PRELUDE: &str = concat!(
    "(function (global) {\n\"use strict\";\n",
    include_str!("js/util.js"),
    include_str!("js/expect.js"),
    include_str!("js/views.js"),
    include_str!("js/sandbox.js"),
    "\n})(globalThis);\n"
);

pub fn source(name: &str) -> Option<&'static str> {
    match name {
        "lodash" => Some(LODASH),
        "crypto-js" => Some(CRYPTO_JS),
        "moment" => Some(MOMENT),
        _ => None,
    }
}
