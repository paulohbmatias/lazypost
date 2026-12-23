mod data;

use chrono::{Duration, Utc};
use data::*;
use rand::Rng;

const HEX: &[u8] = b"0123456789abcdef";
const ALPHANUMERIC: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
const PASSWORD_CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
const UPPER_ALPHANUMERIC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
const UPPER: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const BASE58: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
const JS_DATE_FORMAT: &str = "%a %b %d %Y %H:%M:%S GMT+0000 (Coordinated Universal Time)";
const SECONDS_PER_DAY: i64 = 86_400;
const IMAGE_BASE: &str = "http://lorempixel.com/640/480";
const IMAGE_DATA_URI: &str = "data:image/svg+xml;charset=UTF-8,%3Csvg%20xmlns%3D%22http%3A%2F%2Fwww.w3.org%2F2000%2Fsvg%22%20version%3D%221.1%22%20baseProfile%3D%22full%22%20width%3D%22640%22%20height%3D%22480%22%3E%3Crect%20width%3D%22100%25%22%20height%3D%22100%25%22%20fill%3D%22grey%22%2F%3E%3Ctext%20x%3D%220%22%20y%3D%2220%22%20font-size%3D%2220%22%20text-anchor%3D%22start%22%20fill%3D%22white%22%3E640x480%3C%2Ftext%3E%3C%2Fsvg%3E";

pub const NAMES: &[&str] = &[
    "randomUUID",
    "randomAlphaNumeric",
    "randomBoolean",
    "randomInt",
    "randomColor",
    "randomHexColor",
    "randomAbbreviation",
    "randomIP",
    "randomIPV6",
    "randomMACAddress",
    "randomPassword",
    "randomLocale",
    "randomUserAgent",
    "randomProtocol",
    "randomSemver",
    "randomFirstName",
    "randomLastName",
    "randomFullName",
    "randomNamePrefix",
    "randomNameSuffix",
    "randomJobArea",
    "randomJobDescriptor",
    "randomJobType",
    "randomJobTitle",
    "randomPhoneNumber",
    "randomPhoneNumberExt",
    "randomCity",
    "randomStreetName",
    "randomStreetAddress",
    "randomCountry",
    "randomCountryCode",
    "randomLatitude",
    "randomLongitude",
    "randomAvatarImage",
    "randomImageUrl",
    "randomImageDataUri",
    "randomBankAccount",
    "randomBankAccountName",
    "randomCreditCardMask",
    "randomBankAccountBic",
    "randomBankAccountIban",
    "randomTransactionType",
    "randomCurrencyCode",
    "randomCurrencyName",
    "randomCurrencySymbol",
    "randomBitcoin",
    "randomCompanyName",
    "randomCompanySuffix",
    "randomBs",
    "randomBsAdjective",
    "randomBsBuzz",
    "randomBsNoun",
    "randomCatchPhrase",
    "randomCatchPhraseAdjective",
    "randomCatchPhraseDescriptor",
    "randomCatchPhraseNoun",
    "randomDatabaseColumn",
    "randomDatabaseType",
    "randomDatabaseCollation",
    "randomDatabaseEngine",
    "randomDateFuture",
    "randomDatePast",
    "randomDateRecent",
    "randomWeekday",
    "randomMonth",
    "randomDomainName",
    "randomDomainSuffix",
    "randomDomainWord",
    "randomEmail",
    "randomExampleEmail",
    "randomUserName",
    "randomUrl",
    "randomFileName",
    "randomFileType",
    "randomFileExt",
    "randomCommonFileName",
    "randomCommonFileType",
    "randomCommonFileExt",
    "randomFilePath",
    "randomDirectoryPath",
    "randomMimeType",
    "randomPrice",
    "randomProduct",
    "randomProductAdjective",
    "randomProductMaterial",
    "randomProductName",
    "randomDepartment",
    "randomNoun",
    "randomVerb",
    "randomIngverb",
    "randomAdjective",
    "randomWord",
    "randomWords",
    "randomPhrase",
    "randomLoremWord",
    "randomLoremWords",
    "randomLoremSentence",
    "randomLoremSentences",
    "randomLoremParagraph",
    "randomLoremParagraphs",
    "randomLoremText",
    "randomLoremSlug",
    "randomLoremLines",
];

pub fn generate(name: &str) -> Option<String> {
    let name = name.strip_prefix("random")?;
    common(name)
        .or_else(|| network(name))
        .or_else(|| person(name))
        .or_else(|| location(name))
        .or_else(|| images(name))
        .or_else(|| finance(name))
        .or_else(|| business(name))
        .or_else(|| database(name))
        .or_else(|| dates(name))
        .or_else(|| internet(name))
        .or_else(|| files(name))
        .or_else(|| store(name))
        .or_else(|| grammar(name))
        .or_else(|| lorem(name))
}

fn pick<'a>(list: &[&'a str]) -> &'a str {
    let index = rand::thread_rng().gen_range(0..list.len());
    list[index]
}

fn between(low: usize, high: usize) -> usize {
    rand::thread_rng().gen_range(low..=high)
}

fn from_charset(charset: &[u8], length: usize) -> String {
    let mut rng = rand::thread_rng();
    (0..length)
        .map(|_| char::from(charset[rng.gen_range(0..charset.len())]))
        .collect()
}

fn digits(length: usize) -> String {
    from_charset(b"0123456789", length)
}

fn hex(length: usize) -> String {
    from_charset(HEX, length)
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn pattern(template: &str) -> String {
    template
        .chars()
        .map(|c| match c {
            '#' => char::from(b'0' + rand::thread_rng().gen_range(0..10u8)),
            other => other,
        })
        .collect()
}

fn joined(count: usize, separator: &str, item: fn() -> String) -> String {
    (0..count)
        .map(|_| item())
        .collect::<Vec<_>>()
        .join(separator)
}

fn first_name() -> String {
    pick(FIRST_NAMES).to_string()
}

fn last_name() -> String {
    pick(LAST_NAMES).to_string()
}

fn user_name() -> String {
    let first = first_name();
    let last = last_name();
    match between(0, 2) {
        0 => format!("{first}{}", between(0, 99)),
        1 => format!("{first}.{last}"),
        _ => format!("{first}_{last}"),
    }
}

fn domain_word() -> String {
    pick(LAST_NAMES).to_lowercase()
}

fn domain_name() -> String {
    format!("{}.{}", domain_word(), pick(DOMAIN_SUFFIXES))
}

fn street_name() -> String {
    format!("{} {}", last_name(), pick(STREET_SUFFIXES))
}

fn lorem_word() -> String {
    pick(LOREM_WORDS).to_string()
}

fn lorem_sentence() -> String {
    format!("{}.", capitalize(&joined(between(3, 10), " ", lorem_word)))
}

fn lorem_sentences(count: usize) -> String {
    joined(count, " ", lorem_sentence)
}

fn lorem_paragraph() -> String {
    lorem_sentences(between(3, 6))
}

fn lorem_paragraphs(count: usize) -> String {
    joined(count, "\n \r", lorem_paragraph)
}

fn lorem_lines(count: usize) -> String {
    joined(count, "\n", lorem_sentence)
}

fn lorem_text() -> String {
    match between(0, 5) {
        0 => lorem_word(),
        1 => lorem_sentence(),
        2 => lorem_sentences(between(2, 6)),
        3 => lorem_paragraph(),
        4 => lorem_paragraphs(3),
        _ => lorem_lines(between(1, 5)),
    }
}

fn phrase() -> String {
    let template = pick(PHRASE_TEMPLATES);
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let end = after.find('}').unwrap_or(after.len());
        let word = match &after[..end] {
            "verb" => pick(VERBS),
            "ingverb" => pick(ING_VERBS),
            "adjective" => pick(ADJECTIVES),
            _ => pick(NOUNS),
        };
        out.push_str(word);
        rest = after.get(end + 1..).unwrap_or_default();
    }
    out.push_str(rest);
    out
}

fn js_date(offset_seconds: i64) -> String {
    (Utc::now() + Duration::seconds(offset_seconds))
        .format(JS_DATE_FORMAT)
        .to_string()
}

fn word() -> String {
    pick(WORDS).to_string()
}

fn common(name: &str) -> Option<String> {
    let value = match name {
        "UUID" => uuid::Uuid::new_v4().to_string(),
        "AlphaNumeric" => from_charset(ALPHANUMERIC, 1),
        "Boolean" => rand::thread_rng().gen_bool(0.5).to_string(),
        "Int" => rand::thread_rng().gen_range(0..=1000).to_string(),
        "Color" => pick(COLORS).to_string(),
        "HexColor" => format!("#{}", hex(6)),
        "Abbreviation" => pick(ABBREVIATIONS).to_string(),
        _ => return None,
    };
    Some(value)
}

fn network(name: &str) -> Option<String> {
    let mut rng = rand::thread_rng();
    let value = match name {
        "IP" => format!(
            "{}.{}.{}.{}",
            rng.gen_range(0..=255u8),
            rng.gen_range(0..=255u8),
            rng.gen_range(0..=255u8),
            rng.gen_range(0..=255u8)
        ),
        "IPV6" => (0..8).map(|_| hex(4)).collect::<Vec<_>>().join(":"),
        "MACAddress" => (0..6).map(|_| hex(2)).collect::<Vec<_>>().join(":"),
        "Password" => from_charset(PASSWORD_CHARS, 15),
        "Locale" => pick(LOCALES).to_string(),
        "UserAgent" => pick(USER_AGENTS).to_string(),
        "Protocol" => pick(&["http", "https"]).to_string(),
        "Semver" => format!(
            "{}.{}.{}",
            rng.gen_range(0..10),
            rng.gen_range(0..10),
            rng.gen_range(0..10)
        ),
        _ => return None,
    };
    Some(value)
}

fn person(name: &str) -> Option<String> {
    let value = match name {
        "FirstName" => first_name(),
        "LastName" => last_name(),
        "FullName" => format!("{} {}", first_name(), last_name()),
        "NamePrefix" => pick(NAME_PREFIXES).to_string(),
        "NameSuffix" => pick(NAME_SUFFIXES).to_string(),
        "JobArea" => pick(JOB_AREAS).to_string(),
        "JobDescriptor" => pick(JOB_DESCRIPTORS).to_string(),
        "JobType" => pick(JOB_TYPES).to_string(),
        "JobTitle" => format!(
            "{} {} {}",
            pick(JOB_DESCRIPTORS),
            pick(JOB_AREAS),
            pick(JOB_TYPES)
        ),
        "PhoneNumber" => pattern("###-###-####"),
        "PhoneNumberExt" => pattern("##-###-###-####"),
        _ => return None,
    };
    Some(value)
}

fn location(name: &str) -> Option<String> {
    let mut rng = rand::thread_rng();
    let value = match name {
        "City" => format!("{}{}", last_name(), pick(CITY_SUFFIXES)),
        "StreetName" => street_name(),
        "StreetAddress" => format!("{} {}", rng.gen_range(100..10_000), street_name()),
        "Country" => COUNTRIES[rng.gen_range(0..COUNTRIES.len())].0.to_string(),
        "CountryCode" => COUNTRIES[rng.gen_range(0..COUNTRIES.len())].1.to_string(),
        "Latitude" => format!("{:.4}", rng.gen_range(-90.0..90.0)),
        "Longitude" => format!("{:.4}", rng.gen_range(-180.0..180.0)),
        _ => return None,
    };
    Some(value)
}

fn images(name: &str) -> Option<String> {
    let mut rng = rand::thread_rng();
    match name {
        "AvatarImage" => Some(format!(
            "https://avatars.githubusercontent.com/u/{}",
            rng.gen_range(1..100_000_000)
        )),
        "ImageUrl" => Some(IMAGE_BASE.to_string()),
        "ImageDataUri" => Some(IMAGE_DATA_URI.to_string()),
        _ => IMAGE_CATEGORIES
            .iter()
            .find(|(_, suffix)| *suffix == name)
            .map(|(category, _)| format!("{IMAGE_BASE}/{category}")),
    }
}

fn finance(name: &str) -> Option<String> {
    let mut rng = rand::thread_rng();
    let currency = CURRENCIES[rng.gen_range(0..CURRENCIES.len())];
    let value = match name {
        "BankAccount" => digits(8),
        "BankAccountName" => pick(BANK_ACCOUNT_NAMES).to_string(),
        "CreditCardMask" => digits(4),
        "BankAccountBic" => format!(
            "{}{}",
            from_charset(UPPER, 6),
            from_charset(UPPER_ALPHANUMERIC, 2)
        ),
        "BankAccountIban" => format!(
            "{}{}{}{}",
            from_charset(UPPER, 2),
            digits(2),
            from_charset(UPPER_ALPHANUMERIC, 4),
            digits(14)
        ),
        "TransactionType" => pick(TRANSACTION_TYPES).to_string(),
        "CurrencyCode" => currency.0.to_string(),
        "CurrencyName" => currency.1.to_string(),
        "CurrencySymbol" => currency.2.to_string(),
        "Bitcoin" => format!(
            "{}{}",
            pick(&["1", "3"]),
            from_charset(BASE58, between(25, 33))
        ),
        _ => return None,
    };
    Some(value)
}

fn business(name: &str) -> Option<String> {
    let value = match name {
        "CompanyName" => match between(0, 2) {
            0 => format!("{} {}", last_name(), pick(COMPANY_SUFFIXES)),
            1 => format!("{}-{}", last_name(), last_name()),
            _ => format!("{}, {} and {}", last_name(), last_name(), last_name()),
        },
        "CompanySuffix" => pick(COMPANY_SUFFIXES).to_string(),
        "Bs" => format!(
            "{} {} {}",
            pick(BS_BUZZES),
            pick(BS_ADJECTIVES),
            pick(BS_NOUNS)
        ),
        "BsAdjective" => pick(BS_ADJECTIVES).to_string(),
        "BsBuzz" => pick(BS_BUZZES).to_string(),
        "BsNoun" => pick(BS_NOUNS).to_string(),
        "CatchPhrase" => format!(
            "{} {} {}",
            pick(CATCH_PHRASE_ADJECTIVES),
            pick(CATCH_PHRASE_DESCRIPTORS),
            pick(CATCH_PHRASE_NOUNS)
        ),
        "CatchPhraseAdjective" => pick(CATCH_PHRASE_ADJECTIVES).to_string(),
        "CatchPhraseDescriptor" => pick(CATCH_PHRASE_DESCRIPTORS).to_string(),
        "CatchPhraseNoun" => pick(CATCH_PHRASE_NOUNS).to_string(),
        _ => return None,
    };
    Some(value)
}

fn database(name: &str) -> Option<String> {
    let value = match name {
        "DatabaseColumn" => pick(DATABASE_COLUMNS),
        "DatabaseType" => pick(DATABASE_TYPES),
        "DatabaseCollation" => pick(DATABASE_COLLATIONS),
        "DatabaseEngine" => pick(DATABASE_ENGINES),
        _ => return None,
    };
    Some(value.to_string())
}

fn dates(name: &str) -> Option<String> {
    let mut rng = rand::thread_rng();
    let value = match name {
        "DateFuture" => js_date(rng.gen_range(1..=365 * SECONDS_PER_DAY)),
        "DatePast" => js_date(-rng.gen_range(1..=365 * SECONDS_PER_DAY)),
        "DateRecent" => js_date(-rng.gen_range(1..=SECONDS_PER_DAY)),
        "Weekday" => pick(WEEKDAYS).to_string(),
        "Month" => pick(MONTHS).to_string(),
        _ => return None,
    };
    Some(value)
}

fn internet(name: &str) -> Option<String> {
    let value = match name {
        "DomainName" => domain_name(),
        "DomainSuffix" => pick(DOMAIN_SUFFIXES).to_string(),
        "DomainWord" => domain_word(),
        "Email" => format!("{}@{}", user_name(), pick(FREE_EMAIL_DOMAINS)),
        "ExampleEmail" => format!("{}@{}", user_name(), pick(EXAMPLE_EMAIL_DOMAINS)),
        "UserName" => user_name(),
        "Url" => format!("{}://{}", pick(&["http", "https"]), domain_name()),
        _ => return None,
    };
    Some(value)
}

fn files(name: &str) -> Option<String> {
    let value = match name {
        "FileName" => format!("{}.{}", joined(4, "_", lorem_word), pick(FILE_EXTENSIONS)),
        "FileType" => pick(FILE_TYPES).to_string(),
        "FileExt" => pick(FILE_EXTENSIONS).to_string(),
        "CommonFileName" => format!(
            "{}.{}",
            joined(2, "_", lorem_word),
            pick(COMMON_FILE_EXTENSIONS)
        ),
        "CommonFileType" => pick(COMMON_FILE_TYPES).to_string(),
        "CommonFileExt" => pick(COMMON_FILE_EXTENSIONS).to_string(),
        "FilePath" => format!(
            "/{}/{}.{}",
            pick(&["home", "usr", "var", "opt"]),
            joined(2, "_", lorem_word),
            pick(FILE_EXTENSIONS)
        ),
        "DirectoryPath" => pick(DIRECTORY_PATHS).to_string(),
        "MimeType" => pick(MIME_TYPES).to_string(),
        _ => return None,
    };
    Some(value)
}

fn store(name: &str) -> Option<String> {
    let mut rng = rand::thread_rng();
    let value = match name {
        "Price" => format!("{}.{:02}", rng.gen_range(1..1000), rng.gen_range(0..100)),
        "Product" => pick(PRODUCTS).to_string(),
        "ProductAdjective" => pick(PRODUCT_ADJECTIVES).to_string(),
        "ProductMaterial" => pick(PRODUCT_MATERIALS).to_string(),
        "ProductName" => format!(
            "{} {} {}",
            pick(PRODUCT_ADJECTIVES),
            pick(PRODUCT_MATERIALS),
            pick(PRODUCTS)
        ),
        "Department" => pick(DEPARTMENTS).to_string(),
        _ => return None,
    };
    Some(value)
}

fn grammar(name: &str) -> Option<String> {
    let value = match name {
        "Noun" => pick(NOUNS).to_string(),
        "Verb" => pick(VERBS).to_string(),
        "Ingverb" => pick(ING_VERBS).to_string(),
        "Adjective" => pick(ADJECTIVES).to_string(),
        "Word" => word(),
        "Words" => joined(between(1, 3), " ", word),
        "Phrase" => phrase(),
        _ => return None,
    };
    Some(value)
}

fn lorem(name: &str) -> Option<String> {
    let value = match name {
        "LoremWord" => lorem_word(),
        "LoremWords" => joined(between(2, 5), " ", lorem_word),
        "LoremSentence" => lorem_sentence(),
        "LoremSentences" => lorem_sentences(between(2, 6)),
        "LoremParagraph" => lorem_paragraph(),
        "LoremParagraphs" => lorem_paragraphs(3),
        "LoremText" => lorem_text(),
        "LoremSlug" => joined(3, "-", lorem_word),
        "LoremLines" => lorem_lines(between(1, 5)),
        _ => return None,
    };
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: &[&str] = &[
        "randomUUID",
        "randomAlphaNumeric",
        "randomBoolean",
        "randomInt",
        "randomColor",
        "randomHexColor",
        "randomAbbreviation",
        "randomIP",
        "randomIPV6",
        "randomMACAddress",
        "randomPassword",
        "randomLocale",
        "randomUserAgent",
        "randomProtocol",
        "randomSemver",
        "randomFirstName",
        "randomLastName",
        "randomFullName",
        "randomNamePrefix",
        "randomNameSuffix",
        "randomJobArea",
        "randomJobDescriptor",
        "randomJobTitle",
        "randomJobType",
        "randomPhoneNumber",
        "randomPhoneNumberExt",
        "randomCity",
        "randomStreetName",
        "randomStreetAddress",
        "randomCountry",
        "randomCountryCode",
        "randomLatitude",
        "randomLongitude",
        "randomAvatarImage",
        "randomImageUrl",
        "randomAbstractImage",
        "randomAnimalsImage",
        "randomBusinessImage",
        "randomCatsImage",
        "randomCityImage",
        "randomFoodImage",
        "randomNightlifeImage",
        "randomFashionImage",
        "randomPeopleImage",
        "randomNatureImage",
        "randomSportsImage",
        "randomTransportImage",
        "randomImageDataUri",
        "randomBankAccount",
        "randomBankAccountName",
        "randomCreditCardMask",
        "randomBankAccountBic",
        "randomBankAccountIban",
        "randomTransactionType",
        "randomCurrencyCode",
        "randomCurrencyName",
        "randomCurrencySymbol",
        "randomBitcoin",
        "randomCompanyName",
        "randomCompanySuffix",
        "randomBs",
        "randomBsAdjective",
        "randomBsBuzz",
        "randomBsNoun",
        "randomCatchPhrase",
        "randomCatchPhraseAdjective",
        "randomCatchPhraseDescriptor",
        "randomCatchPhraseNoun",
        "randomDatabaseColumn",
        "randomDatabaseType",
        "randomDatabaseCollation",
        "randomDatabaseEngine",
        "randomDateFuture",
        "randomDatePast",
        "randomDateRecent",
        "randomWeekday",
        "randomMonth",
        "randomDomainName",
        "randomDomainSuffix",
        "randomDomainWord",
        "randomEmail",
        "randomExampleEmail",
        "randomUserName",
        "randomUrl",
        "randomFileName",
        "randomFileType",
        "randomFileExt",
        "randomCommonFileName",
        "randomCommonFileType",
        "randomCommonFileExt",
        "randomFilePath",
        "randomDirectoryPath",
        "randomMimeType",
        "randomPrice",
        "randomProduct",
        "randomProductAdjective",
        "randomProductMaterial",
        "randomProductName",
        "randomDepartment",
        "randomNoun",
        "randomVerb",
        "randomIngverb",
        "randomAdjective",
        "randomWord",
        "randomWords",
        "randomPhrase",
        "randomLoremWord",
        "randomLoremWords",
        "randomLoremSentence",
        "randomLoremSentences",
        "randomLoremParagraph",
        "randomLoremParagraphs",
        "randomLoremText",
        "randomLoremSlug",
        "randomLoremLines",
    ];

    fn value(name: &str) -> String {
        generate(name).unwrap_or_default()
    }

    #[test]
    fn every_documented_name_resolves_to_a_value() {
        for name in NAMES {
            let result = generate(name);
            assert!(result.as_deref().is_some_and(|v| !v.is_empty()), "{name}");
        }
    }

    #[test]
    fn unknown_names_are_rejected() {
        assert!(generate("randomNope").is_none());
        assert!(generate("uuid").is_none());
    }

    #[test]
    fn numbers_are_in_range() {
        for _ in 0..200 {
            assert!(value("randomInt").parse::<u32>().is_ok_and(|n| n <= 1000));
        }
    }

    #[test]
    fn identifiers_have_expected_shape() {
        assert_eq!(value("randomUUID").len(), 36);
        let color = value("randomHexColor");
        assert_eq!(color.len(), 7);
        assert!(color.starts_with('#'));
        assert!(color[1..].chars().all(|c| c.is_ascii_hexdigit()));
        let semver: Vec<_> = value("randomSemver")
            .split('.')
            .map(str::to_string)
            .collect();
        assert_eq!(semver.len(), 3);
        assert!(semver.iter().all(|p| p.parse::<u8>().is_ok()));
        assert!(value("randomBoolean").parse::<bool>().is_ok());
        assert_eq!(value("randomAlphaNumeric").len(), 1);
        assert_eq!(value("randomPassword").len(), 15);
    }

    #[test]
    fn network_values_have_expected_shape() {
        let ip = value("randomIP");
        assert_eq!(ip.split('.').filter(|o| o.parse::<u8>().is_ok()).count(), 4);
        let ipv6 = value("randomIPV6");
        assert_eq!(ipv6.split(':').filter(|g| g.len() == 4).count(), 8);
        let mac = value("randomMACAddress");
        assert_eq!(mac.split(':').filter(|g| g.len() == 2).count(), 6);
        assert!(["http", "https"].contains(&value("randomProtocol").as_str()));
    }

    #[test]
    fn internet_values_have_expected_shape() {
        let email = value("randomEmail");
        let (user, domain) = email.split_once('@').unwrap_or_default();
        assert!(!user.is_empty());
        assert!(domain.contains('.'));
        assert!(value("randomExampleEmail").contains("@example."));
        assert!(value("randomDomainName").contains('.'));
        let url = value("randomUrl");
        assert!(url.starts_with("http://") || url.starts_with("https://"));
        assert!(value("randomAvatarImage").starts_with("https://avatars.githubusercontent.com/u/"));
        assert!(value("randomCatsImage").ends_with("/640/480/cats"));
        assert!(value("randomImageDataUri").starts_with("data:image/svg+xml"));
    }

    #[test]
    fn finance_and_store_values_have_expected_shape() {
        let price = value("randomPrice");
        let (whole, cents) = price.split_once('.').unwrap_or_default();
        assert!(whole.parse::<u32>().is_ok());
        assert_eq!(cents.len(), 2);
        assert_eq!(value("randomCreditCardMask").len(), 4);
        let account = value("randomBankAccount");
        assert_eq!(account.len(), 8);
        assert!(account.chars().all(|c| c.is_ascii_digit()));
        assert_eq!(value("randomCurrencyCode").len(), 3);
        assert_eq!(value("randomBankAccountBic").len(), 8);
        assert!(value("randomBitcoin").starts_with(['1', '3']));
        assert_eq!(value("randomProductName").split(' ').count(), 3);
    }

    #[test]
    fn phone_and_location_values_have_expected_shape() {
        let phone = value("randomPhoneNumber");
        let groups: Vec<_> = phone.split('-').map(str::len).collect();
        assert_eq!(groups, vec![3, 3, 4]);
        assert_eq!(value("randomPhoneNumberExt").split('-').count(), 4);
        assert_eq!(value("randomCountryCode").len(), 2);
        let latitude = value("randomLatitude").parse::<f64>().unwrap_or(f64::NAN);
        assert!((-90.0..=90.0).contains(&latitude));
        let longitude = value("randomLongitude").parse::<f64>().unwrap_or(f64::NAN);
        assert!((-180.0..=180.0).contains(&longitude));
        assert!(value("randomStreetAddress").split(' ').count() >= 3);
    }

    #[test]
    fn dates_use_javascript_format() {
        for name in ["randomDateFuture", "randomDatePast", "randomDateRecent"] {
            let date = value(name);
            assert!(
                date.ends_with("GMT+0000 (Coordinated Universal Time)"),
                "{date}"
            );
            assert_eq!(date.split(' ').count(), 9);
        }
        assert!(WEEKDAYS.contains(&value("randomWeekday").as_str()));
        assert!(MONTHS.contains(&value("randomMonth").as_str()));
    }

    #[test]
    fn text_values_have_expected_shape() {
        let sentence = value("randomLoremSentence");
        assert!(sentence.ends_with('.'));
        assert!(sentence.starts_with(|c: char| c.is_uppercase()));
        assert_eq!(value("randomLoremSlug").split('-').count(), 3);
        assert!((1..=5).contains(&value("randomLoremLines").lines().count()));
        assert!(value("randomPhrase").ends_with('!'));
        assert!(!value("randomPhrase").contains('{'));
        assert_eq!(value("randomFullName").split(' ').count(), 2);
        assert!(value("randomFileName").contains('.'));
        assert!(value("randomFilePath").starts_with('/'));
        assert!(value("randomMimeType").contains('/'));
    }
}
