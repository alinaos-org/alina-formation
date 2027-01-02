//! Money for direct API requests. Every request is priced at its worst case
//! and held against the owner's ceilings in one transaction before it
//! leaves. The provider's own token report settles it. A request whose
//! outcome is unknown keeps its whole hold.
use crate::{Result, Store, bench::*, budget};
use rusqlite::{
    Connection, OpenFlags, OptionalExtension, Transaction, TransactionBehavior, params,
};
use std::{
    borrow::Cow,
    fs,
    io::Read,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
    time::Duration,
};

/// The day these prices were read from the providers' own pages:
/// platform.claude.com/docs/en/about-claude/pricing and
/// developers.openai.com/api/docs/pricing.
pub const PRICED: &str = "2026-12-25";
/// The same for the providers added later: docs.grok.com/docs/models,
/// ai.google.dev/gemini-api/docs/pricing and docs.abliteration.ai/pricing.
const LATER: &str = "2026-12-31";
/// A router's prices come with its list of models and change with it.
const ROUTER_DAYS: i64 = 3;
/// An old list cannot bound a request, so metered requests stop after this.
const PRICE_DAYS: i64 = 90;
/// The most output, reasoning included, one request may produce.
pub const MAX_OUTPUT: u64 = 32_000;
/// Room for the few tokens a provider adds around the text.
const OVERHEAD: u64 = 2048;

/// Micro-dollars for a million tokens.
#[derive(Clone, Copy, Debug)]
struct Rate {
    input: u64,
    write: u64,
    cached: u64,
    output: u64,
}

#[derive(Clone, Debug)]
pub struct Price {
    pub provider: Provider,
    pub model: Cow<'static, str>,
    /// When it was read.
    day: Cow<'static, str>,
    base: Rate,
    /// Rates for the whole request once its input passes this many tokens.
    long: Option<(u64, Rate)>,
}

const fn rate(input: u64, write: u64, cached: u64, output: u64) -> Rate {
    Rate {
        input,
        write,
        cached,
        output,
    }
}

/// xAI's newest model is priced as after its beta. Google's tokens are priced
/// as if each was written to a cache, which it may bill from 2027-01-12 and
/// does not report.
pub const PRICES: [Price; 20] = [
    Price {
        provider: Provider::Anthropic,
        model: Cow::Borrowed("claude-haiku-5-5"),
        day: Cow::Borrowed(PRICED),
        base: rate(100_000, 125_000, 10_000, 500_000),
        long: Some((100_000, rate(500_000, 625_000, 50_000, 2_500_000))),
    },
    Price {
        provider: Provider::Anthropic,
        model: Cow::Borrowed("claude-sonnet-5-6"),
        day: Cow::Borrowed(PRICED),
        base: rate(2_000_000, 2_500_000, 100_000, 10_000_000),
        long: None,
    },
    Price {
        provider: Provider::Anthropic,
        model: Cow::Borrowed("claude-opus-5-6"),
        day: Cow::Borrowed(PRICED),
        base: rate(4_000_000, 5_000_000, 200_000, 20_000_000),
        long: None,
    },
    Price {
        provider: Provider::Anthropic,
        model: Cow::Borrowed("claude-fable-5-2"),
        day: Cow::Borrowed(PRICED),
        base: rate(8_000_000, 10_000_000, 200_000, 40_000_000),
        long: None,
    },
    Price {
        provider: Provider::Openai,
        model: Cow::Borrowed("gpt-6-luna"),
        day: Cow::Borrowed(PRICED),
        base: rate(100_000, 125_000, 10_000, 500_000),
        long: Some((272_000, rate(200_000, 250_000, 20_000, 750_000))),
    },
    Price {
        provider: Provider::Openai,
        model: Cow::Borrowed("gpt-6.1-terra"),
        day: Cow::Borrowed(PRICED),
        base: rate(1_000_000, 1_250_000, 50_000, 5_000_000),
        long: Some((272_000, rate(2_000_000, 2_500_000, 100_000, 7_500_000))),
    },
    Price {
        provider: Provider::Openai,
        model: Cow::Borrowed("gpt-6.2-sol"),
        day: Cow::Borrowed(PRICED),
        base: rate(2_000_000, 2_500_000, 100_000, 10_000_000),
        long: Some((272_000, rate(4_000_000, 5_000_000, 200_000, 15_000_000))),
    },
    Price {
        provider: Provider::Xai,
        model: Cow::Borrowed("grok-5-beta"),
        day: Cow::Borrowed(LATER),
        base: rate(2_000_000, 2_000_000, 200_000, 6_000_000),
        long: Some((256_000, rate(4_000_000, 4_000_000, 400_000, 12_000_000))),
    },
    Price {
        provider: Provider::Xai,
        model: Cow::Borrowed("grok-4.7"),
        day: Cow::Borrowed(LATER),
        base: rate(2_000_000, 2_000_000, 500_000, 6_000_000),
        long: Some((199_999, rate(4_000_000, 4_000_000, 1_000_000, 12_000_000))),
    },
    Price {
        provider: Provider::Xai,
        model: Cow::Borrowed("grok-4.6"),
        day: Cow::Borrowed(LATER),
        base: rate(2_000_000, 2_000_000, 500_000, 6_000_000),
        long: Some((199_999, rate(4_000_000, 4_000_000, 1_000_000, 12_000_000))),
    },
    Price {
        provider: Provider::Xai,
        model: Cow::Borrowed("grok-4.5"),
        day: Cow::Borrowed(LATER),
        base: rate(2_000_000, 2_000_000, 300_000, 6_000_000),
        long: Some((199_999, rate(4_000_000, 4_000_000, 600_000, 12_000_000))),
    },
    Price {
        provider: Provider::Xai,
        model: Cow::Borrowed("grok-4.3"),
        day: Cow::Borrowed(LATER),
        base: rate(1_250_000, 1_250_000, 200_000, 2_500_000),
        long: Some((199_999, rate(2_500_000, 2_500_000, 400_000, 5_000_000))),
    },
    Price {
        provider: Provider::Google,
        model: Cow::Borrowed("gemini-4-carbon"),
        day: Cow::Borrowed(LATER),
        base: rate(5_000_000, 5_000_000, 200_000, 20_000_000),
        long: None,
    },
    Price {
        provider: Provider::Google,
        model: Cow::Borrowed("gemini-4-neon"),
        day: Cow::Borrowed(LATER),
        base: rate(3_750_000, 3_750_000, 150_000, 15_000_000),
        long: None,
    },
    Price {
        provider: Provider::Google,
        model: Cow::Borrowed("gemini-4-hydrogen"),
        day: Cow::Borrowed(LATER),
        base: rate(1_875_000, 1_875_000, 75_000, 7_500_000),
        long: None,
    },
    Price {
        provider: Provider::Google,
        model: Cow::Borrowed("gemini-helium"),
        day: Cow::Borrowed(LATER),
        base: rate(1_875_000, 1_875_000, 75_000, 7_500_000),
        long: None,
    },
    Price {
        provider: Provider::Google,
        model: Cow::Borrowed("gemini-3.8-flash"),
        day: Cow::Borrowed(LATER),
        base: rate(1_500_000, 1_500_000, 150_000, 7_500_000),
        long: None,
    },
    Price {
        provider: Provider::Abliteration,
        model: Cow::Borrowed("arlen-1"),
        day: Cow::Borrowed(LATER),
        base: rate(3_000_000, 3_000_000, 300_000, 10_000_000),
        long: None,
    },
    Price {
        provider: Provider::Abliteration,
        model: Cow::Borrowed("abliterated-model"),
        day: Cow::Borrowed(LATER),
        base: rate(1_000_000, 1_000_000, 100_000, 3_000_000),
        long: None,
    },
    Price {
        provider: Provider::Abliteration,
        model: Cow::Borrowed("abliterated-model-large-flash-v2"),
        day: Cow::Borrowed(LATER),
        base: rate(1_000_000, 1_000_000, 100_000, 2_000_000),
        long: None,
    },
];

const UNPRICED: &str =
    "Formation has no price for that model, so it cannot bound the cost. Nothing was sent.";

/// Whether a request to this model could have a price at all. A router's own
/// choice among models has none, because the model is not known before.
pub fn known(provider: Provider, model: &str) -> Result<()> {
    let priced = if provider.routes() {
        !model.is_empty() && !model.starts_with("orcarouter/")
    } else {
        PRICES
            .iter()
            .any(|p| p.provider == provider && p.model == model)
    };
    priced.then_some(()).ok_or_else(|| UNPRICED.into())
}

pub fn price(provider: Provider, model: &str) -> Result<Price> {
    known(provider, model)?;
    if provider.routes() {
        return learned(&open()?, provider, model)?.ok_or_else(|| UNPRICED.into());
    }
    PRICES
        .iter()
        .find(|p| p.provider == provider && p.model == model)
        .cloned()
        .ok_or_else(|| UNPRICED.into())
}

fn learned(db: &Connection, provider: Provider, model: &str) -> Result<Option<Price>> {
    Ok(db
        .query_row(
            "SELECT day,input,write,cached,output FROM api_prices WHERE provider=? AND model=?",
            [provider.code(), model],
            |r| {
                Ok(Price {
                    provider,
                    model: Cow::Owned(model.into()),
                    day: Cow::Owned(r.get(0)?),
                    base: Rate {
                        input: r.get::<_, i64>(1)?.unsigned_abs(),
                        write: r.get::<_, i64>(2)?.unsigned_abs(),
                        cached: r.get::<_, i64>(3)?.unsigned_abs(),
                        output: r.get::<_, i64>(4)?.unsigned_abs(),
                    },
                    long: None,
                })
            },
        )
        .optional()?)
}

/// Whether a router's prices were read today or the day before.
pub fn recent(price: &Price) -> bool {
    open().is_ok_and(|db| days(&db, &price.day).is_ok_and(|days| days <= 1))
}

fn days(db: &Connection, day: &str) -> Result<i64> {
    Ok(db.query_row(
        "SELECT cast(julianday('now')-julianday(?) AS INTEGER)",
        [day],
        |r| r.get(0),
    )?)
}

/// What a router asks for a model, in micro-dollars for a million tokens.
pub struct Listed {
    pub model: String,
    pub input: u64,
    pub write: Option<u64>,
    pub cached: Option<u64>,
    pub output: u64,
}

/// Keep the prices a router gave with its list, in place of the last ones.
pub fn learn(provider: Provider, list: &[Listed]) -> Result<()> {
    teach(&mut open()?, provider, list)
}

fn teach(db: &mut Connection, provider: Provider, list: &[Listed]) -> Result<()> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute("DELETE FROM api_prices WHERE provider=?", [provider.code()])?;
    for l in list {
        // Without a word about its cache, writing costs the most any maker
        // asks and reading saves nothing.
        let write = l.write.unwrap_or(0).max(l.input.saturating_mul(5) / 4);
        let cached = l.cached.unwrap_or(l.input);
        tx.execute(
            "INSERT OR REPLACE INTO api_prices(provider,model,day,input,write,cached,output)
             VALUES(?,?,date('now'),?,?,?,?)",
            params![
                provider.code(),
                l.model,
                l.input as i64,
                write as i64,
                cached as i64,
                l.output as i64
            ],
        )?;
    }
    tx.commit()?;
    Ok(())
}

/// The list price of a request of about this size, whichever way the model is
/// reached. For a subscription it only says how heavy a model is.
pub fn likely(model: &str, bytes: usize) -> Option<i64> {
    let model = plain_model(model);
    PRICES
        .iter()
        .find(|p| plain_model(&p.model) == model)?
        .likely(bytes)
}

/// Tokens as the provider reported them. `input` is all input. `cached` and
/// `written` are the parts of it read from and written to a cache.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tokens {
    pub input: u64,
    pub cached: u64,
    pub written: u64,
    pub output: u64,
}

impl Price {
    /// Micro-dollars, rounded up.
    fn cost(&self, t: Tokens) -> Option<i64> {
        let r = match self.long {
            Some((over, long)) if t.input > over => long,
            _ => self.base,
        };
        let plain = t.input.checked_sub(t.cached)?.checked_sub(t.written)?;
        let total = [
            (plain, r.input),
            (t.cached, r.cached),
            (t.written, r.write),
            (t.output, r.output),
        ]
        .into_iter()
        .try_fold(0u128, |sum, (n, rate)| {
            sum.checked_add(u128::from(n) * u128::from(rate))
        })?;
        i64::try_from(total.div_ceil(1_000_000)).ok()
    }

    /// About what a request of this many bytes costs, to compare models only.
    pub fn likely(&self, bytes: usize) -> Option<i64> {
        self.cost(Tokens {
            input: bytes as u64 / 3,
            output: 8_000,
            ..Tokens::default()
        })
    }

    /// The most a request of this many bytes can cost. A token is never
    /// shorter than a byte, and every byte is priced as a cache write.
    pub fn bound(&self, bytes: usize) -> Option<i64> {
        let input = (bytes as u64).checked_add(OVERHEAD)?;
        self.cost(Tokens {
            input,
            cached: 0,
            written: input,
            output: MAX_OUTPUT,
        })
    }
}

fn open() -> Result<Connection> {
    let db = Connection::open_with_flags(
        Store::private_root()?.join("chats.sqlite3"),
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )
    .map_err(|_| "Create a project first.")?;
    db.busy_timeout(Duration::from_secs(5))?;
    db.execute_batch(
        "PRAGMA trusted_schema=OFF; PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL;",
    )?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version != crate::store::SCHEMA_VERSION {
        return Err("Open Formation once to update its conversation library.".into());
    }
    Ok(db)
}

fn month(tx: &Transaction) -> Result<String> {
    Ok(tx.query_row("SELECT strftime('%Y-%m','now')", [], |r| r.get(0))?)
}

/// Settled and held micro-dollars for one provider this month.
fn used(tx: &Transaction, provider: Provider, month: &str) -> Result<(i64, i64)> {
    Ok(tx.query_row(
        "SELECT coalesce(sum(r.actual),0),
            coalesce(sum(CASE WHEN r.state IN ('reserved','started','uncertain') THEN r.maximum ELSE 0 END),0)
         FROM api_charges c JOIN reservations r ON r.id=c.reservation
         WHERE c.provider=? AND c.month=?",
        params![provider.code(), month],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?)
}

fn account(tx: &Transaction, provider: Provider) -> Result<Account> {
    let month = month(tx)?;
    let (spent, held) = used(tx, provider, &month)?;
    let mut account = tx.query_row(
        "SELECT revision,enabled,key_file,monthly,blocked FROM api_accounts WHERE provider=?",
        [provider.code()],
        |r| {
            Ok(Account {
                provider,
                revision: r.get(0)?,
                enabled: r.get(1)?,
                key_file: r.get(2)?,
                monthly: budget::usd(r.get(3)?),
                blocked: r.get(4)?,
                spent: budget::usd(spent),
                held: budget::usd(held),
                requests: 0,
                models: PRICES
                    .iter()
                    .filter(|p| p.provider == provider)
                    .map(|p| p.model.to_string())
                    .collect(),
            })
        },
    )?;
    if provider.routes() {
        let mut q = tx.prepare("SELECT model FROM api_prices WHERE provider=? ORDER BY model")?;
        account.models = q
            .query_map([provider.code()], |r| r.get(0))?
            .collect::<std::result::Result<_, _>>()?;
    }
    account.requests = tx.query_row(
        "SELECT count(*) FROM api_charges c JOIN reservations r ON r.id=c.reservation
         WHERE c.provider=? AND c.month=? AND r.state<>'released'",
        params![provider.code(), month],
        |r| r.get(0),
    )?;
    Ok(account)
}

fn list(db: &mut Connection) -> Result<View> {
    let tx = db.transaction()?;
    let accounts = Provider::ALL
        .iter()
        .map(|p| account(&tx, *p))
        .collect::<Result<_>>()?;
    Ok(View::Accounts {
        accounts,
        priced: PRICED.into(),
    })
}

pub fn accounts() -> Result<View> {
    list(&mut open()?)
}

/// Save the owner's choice for one provider. Saving clears a block, because
/// the owner has looked at the account.
pub fn save(
    provider: Provider,
    previous: i64,
    enabled: bool,
    key_file: &str,
    monthly: &str,
) -> Result<View> {
    let mut db = open()?;
    let monthly = budget::parse(monthly)?;
    if enabled {
        // Say now what a request would only find out later.
        key(key_file)?;
        if monthly == 0 {
            return Err("Set a monthly ceiling above zero for this account.".into());
        }
    } else if key_file.len() > 4096 || key_file.chars().any(hidden) {
        return Err("Give the full path of a key file.".into());
    }
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if tx.execute(
        "UPDATE api_accounts SET revision=revision+1,enabled=?,key_file=?,monthly=?,blocked=''
         WHERE provider=? AND revision=?",
        params![enabled, key_file, monthly, provider.code(), previous],
    )? != 1
    {
        return Err("That account changed since it was read. Read it again.".into());
    }
    tx.commit()?;
    list(&mut db)
}

/// A key's place is a file that holds only the key, or one named entry of a
/// private settings file, written `/full/path#NAME`.
fn place(text: &str) -> (&str, Option<&str>) {
    match text.rsplit_once('#') {
        Some((path, name))
            if name.starts_with(|c: char| c.is_ascii_uppercase())
                && name
                    .bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_') =>
        {
            (path, Some(name))
        }
        _ => (text, None),
    }
}

/// Read a key for the one request that needs it. No error repeats any of it.
/// From a settings file only the named entry is kept.
pub fn key(text: &str) -> Result<String> {
    const WHERE: &str =
        "The API key file must be a full path to a private file you own, readable by you alone.";
    let (path, name) = place(text);
    if !Path::new(path).is_absolute() || text.len() > 4096 || text.chars().any(hidden) {
        return Err(WHERE.into());
    }
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
        .open(path)
        .map_err(|_| WHERE)?;
    let meta = file.metadata().map_err(|_| WHERE)?;
    if !meta.is_file() || meta.mode() & 0o077 != 0 || meta.uid() != unsafe { libc::geteuid() } {
        return Err(WHERE.into());
    }
    let mut text = String::new();
    file.take(if name.is_some() { 256 * 1024 } else { 1024 })
        .read_to_string(&mut text)
        .map_err(|_| WHERE)?;
    let key = match name {
        None => text.trim(),
        Some(name) => {
            let mut found = text.lines().filter_map(|line| {
                let line = line.trim();
                let line = line.strip_prefix("export ").unwrap_or(line);
                line.strip_prefix(name)?.strip_prefix('=')
            });
            let (Some(value), None) = (found.next(), found.next()) else {
                return Err("The settings file must have that entry exactly once.".into());
            };
            ['"', '\'']
                .iter()
                .find_map(|q| value.strip_prefix(*q)?.strip_suffix(*q))
                .unwrap_or(value)
        }
    };
    if !(8..=512).contains(&key.len()) || !key.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(if name.is_some() {
            "That entry must hold one key and nothing else."
        } else {
            "The API key file must hold one key and nothing else."
        }
        .into());
    }
    Ok(key.to_owned())
}

/// An amount held for one request that is about to leave.
#[derive(Debug)]
pub struct Hold {
    id: i64,
    pub maximum: i64,
    pub key_file: String,
}

/// Hold a request's worst case against every ceiling, or refuse it.
pub fn hold(project: i64, price: &Price, bytes: usize) -> Result<Hold> {
    reserve(&mut open()?, project, price, bytes)
}

/// Whether a request of this size would fit under every ceiling now, and the
/// most it could cost. Nothing is held.
pub fn fits(project: i64, price: &Price, bytes: usize) -> Result<i64> {
    let mut db = open()?;
    let tx = db.transaction()?;
    Ok(place_hold(&tx, project, price, bytes)?.maximum)
}

fn reserve(db: &mut Connection, project: i64, price: &Price, bytes: usize) -> Result<Hold> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let hold = place_hold(&tx, project, price, bytes)?;
    tx.commit()?;
    Ok(hold)
}

/// The caller commits it, or drops it to have only asked.
fn place_hold(tx: &Transaction, project: i64, price: &Price, bytes: usize) -> Result<Hold> {
    let name = price.provider.name();
    let maximum = price.bound(bytes).ok_or("The cost cannot be bounded.")?;
    let (enabled, key_file, monthly, blocked): (bool, String, i64, String) = tx.query_row(
        "SELECT enabled,key_file,monthly,blocked FROM api_accounts WHERE provider=?",
        [price.provider.code()],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    if !enabled {
        return Err(format!("The {name} account is off. Nothing was sent.").into());
    }
    if !blocked.is_empty() {
        return Err(
            format!("{name} is paused. {blocked} Save the account to use it again.").into(),
        );
    }
    let most = if price.provider.routes() {
        ROUTER_DAYS
    } else {
        PRICE_DAYS
    };
    if days(tx, &price.day)? > most {
        if price.provider.routes() {
            return Err(format!("{name}'s prices are too old to bound a request. Read its list of models again. Nothing was sent.").into());
        }
        return Err("Formation's price list is too old to bound a request. Update Formation. Nothing was sent.".into());
    }
    let over = |what: &str| -> Result<Hold> {
        Err(format!(
            "This request could cost up to ${}, which is over the {what}. Nothing was sent.",
            budget::usd(maximum)
        )
        .into())
    };
    let month = month(tx)?;
    let (spent, held) = used(tx, price.provider, &month)?;
    if maximum > monthly.saturating_sub(spent).saturating_sub(held) {
        return over(&format!("{name} monthly ceiling"));
    }
    let (day, revision, profile, daily): (String, i64, i64, i64) = tx.query_row(
        "SELECT date('now'),revision,daily,
            coalesce((SELECT daily FROM project_limits WHERE project=?),0)
         FROM spending_policy",
        [project],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    if maximum > budget::usage(tx, &day, Some(project), daily)?.1 {
        return over("project's daily limit");
    }
    if maximum > budget::usage(tx, &day, None, profile)?.1 {
        return over("daily limit for all projects");
    }
    tx.execute(
        "INSERT INTO reservations(project,revision,day,maximum,state) VALUES(?,?,?,?,'started')",
        params![project, revision, day, maximum],
    )?;
    let id = tx.last_insert_rowid();
    tx.execute(
        "INSERT INTO api_charges(reservation,provider,model,month) VALUES(?,?,?,?)",
        params![id, price.provider.code(), price.model.as_ref(), month],
    )?;
    Ok(Hold {
        id,
        maximum,
        key_file,
    })
}

/// What became of a request that was held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// The provider refused it before doing any work.
    Unbilled,
    /// The provider reported what it used.
    /// The second part is what it says it charged, in micro-dollars.
    Used(Tokens, Option<i64>),
    /// Nobody can say. The hold stays.
    Unknown,
}

/// Close a hold. Returns the settled micro-dollars, or none while uncertain.
pub fn close(hold: &Hold, price: &Price, end: End, block: Option<&str>) -> Result<Option<i64>> {
    finish(&mut open()?, hold, price, end, block)
}

fn finish(
    db: &mut Connection,
    hold: &Hold,
    price: &Price,
    end: End,
    block: Option<&str>,
) -> Result<Option<i64>> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut block = block.map(str::to_owned);
    let cost = match end {
        End::Unbilled => Some(0),
        // The higher of its token report and its own sum, never the lower.
        End::Used(t, said) => price
            .cost(t)
            .map(|c| c.max(said.unwrap_or(0)))
            .filter(|c| *c <= hold.maximum),
        End::Unknown => None,
    };
    if let End::Used(t, _) = end {
        tx.execute(
            "UPDATE api_charges SET input=?,cached=?,output=? WHERE reservation=?",
            params![t.input as i64, t.cached as i64, t.output as i64, hold.id],
        )?;
        if cost.is_none() {
            block = Some("A request reported more use than its bound.".into());
        }
    }
    let (state, actual) = match (end, cost) {
        (End::Unbilled, _) => ("released", None),
        (_, Some(cost)) => ("settled", Some(cost)),
        (_, None) => ("uncertain", None),
    };
    if tx.execute(
        "UPDATE reservations SET state=?,actual=? WHERE id=? AND state IN ('started','uncertain')",
        params![state, actual, hold.id],
    )? != 1
    {
        return Err("A metered request was already settled.".into());
    }
    if let Some(why) = block {
        tx.execute(
            "UPDATE api_accounts SET blocked=? WHERE provider=?",
            params![why, price.provider.code()],
        )?;
    }
    tx.commit()?;
    Ok(cost)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LUNA: &Price = &PRICES[4];

    fn ledger() -> Connection {
        let mut db = Connection::open_in_memory().unwrap();
        Store::migrate(&mut db).unwrap();
        db.execute_batch(
            "INSERT INTO projects(id,name) VALUES(41,'Synthetic');
             UPDATE spending_policy SET daily=1000000;
             INSERT INTO project_limits VALUES(41,1000000,0);
             UPDATE api_accounts SET enabled=1,monthly=49000 WHERE provider='openai';",
        )
        .unwrap();
        db
    }

    fn refused(db: &mut Connection, needle: &str) {
        let e = reserve(db, 41, LUNA, 1000).unwrap_err().to_string();
        assert!(e.contains(needle), "{e}");
    }

    #[test]
    fn a_bound_covers_every_rate_and_the_long_prompt_step() {
        // 100,001 tokens of input move the whole request to the long rate.
        let haiku = &PRICES[0];
        let at = |input| {
            haiku
                .cost(Tokens {
                    input,
                    output: 1000,
                    ..Tokens::default()
                })
                .unwrap()
        };
        assert_eq!(at(100_000), 10_500);
        assert_eq!(at(100_001), 52_501);
        for p in &PRICES {
            for bytes in [0, 99_000, 300_000, 384 * 1024] {
                let input = bytes as u64;
                for (cached, written) in [(0, 0), (input, 0), (0, input), (input / 2, input / 2)] {
                    let real = p.cost(Tokens {
                        input,
                        cached,
                        written,
                        output: MAX_OUTPUT,
                    });
                    assert!(real.unwrap() <= p.bound(bytes).unwrap(), "{}", p.model);
                }
            }
        }
        // More cached than read is not a report anyone can price.
        let odd = Tokens {
            input: 1,
            cached: 2,
            ..Tokens::default()
        };
        assert_eq!(LUNA.cost(odd), None);
        assert!(price(Provider::Openai, "claude-haiku-5-5").is_err());
    }

    #[test]
    fn a_routers_prices_are_its_own_and_soon_too_old() {
        let mut db = ledger();
        db.execute_batch("UPDATE api_accounts SET enabled=1,monthly=900000")
            .unwrap();
        let (orca, model) = (Provider::Orcarouter, "anthropic/claude-haiku-5.5");
        assert!(known(orca, model).is_ok() && known(orca, "orcarouter/auto").is_err());
        assert!(learned(&db, orca, model).unwrap().is_none());
        let listed = Listed {
            model: model.into(),
            input: 100_000,
            write: None,
            cached: None,
            output: 500_000,
        };
        teach(&mut db, orca, &[listed]).unwrap();
        let price = learned(&db, orca, model).unwrap().unwrap();
        assert_eq!((price.base.write, price.base.cached), (125_000, 100_000));
        assert_eq!(reserve(&mut db, 41, &price, 1000).unwrap().maximum, 16_381);
        db.execute_batch("UPDATE api_prices SET day=date('now','-4 days')")
            .unwrap();
        let price = learned(&db, orca, model).unwrap().unwrap();
        let e = reserve(&mut db, 41, &price, 1000).unwrap_err().to_string();
        assert!(e.contains("too old"), "{e}");
        // One model is as heavy whichever way it is reached.
        assert_eq!(likely(model, 9), likely("claude-haiku-5-5", 9));
    }

    #[test]
    fn every_ceiling_holds_and_an_unknown_outcome_keeps_its_hold() {
        let mut db = ledger();
        // 3,048 written tokens and 32,000 output tokens: 16,381 micro-dollars.
        let first = reserve(&mut db, 41, LUNA, 1000).unwrap();
        assert_eq!(first.maximum, 16_381);
        let used = Tokens {
            input: 1000,
            cached: 0,
            written: 0,
            output: 100,
        };
        assert_eq!(
            finish(&mut db, &first, LUNA, End::Used(used, None), None).unwrap(),
            Some(150)
        );
        assert!(finish(&mut db, &first, LUNA, End::Unbilled, None).is_err());
        let second = reserve(&mut db, 41, LUNA, 1000).unwrap();
        assert_eq!(
            finish(&mut db, &second, LUNA, End::Unknown, None).unwrap(),
            None
        );
        let third = reserve(&mut db, 41, LUNA, 1000).unwrap();
        // 150 settled and two holds leave less than one more worst case.
        refused(&mut db, "monthly ceiling");
        // A refusal by the provider gives its hold back.
        finish(&mut db, &third, LUNA, End::Unbilled, None).unwrap();
        let fourth = reserve(&mut db, 41, LUNA, 1000).unwrap();
        // A restart cannot turn a request in flight into a free one.
        let tx = db.transaction().unwrap();
        budget::recover(&tx).unwrap();
        tx.commit().unwrap();
        refused(&mut db, "monthly ceiling");
        assert_eq!(
            finish(&mut db, &fourth, LUNA, End::Used(used, None), None).unwrap(),
            Some(150)
        );
    }

    #[test]
    fn an_account_is_off_until_every_limit_allows_it() {
        let mut db = ledger();
        for (sql, needle) in [
            ("UPDATE api_accounts SET enabled=0", "is off"),
            (
                "UPDATE api_accounts SET enabled=1,blocked='No credit.'",
                "No credit.",
            ),
            (
                "UPDATE api_accounts SET blocked='',monthly=16380",
                "monthly ceiling",
            ),
            (
                "UPDATE api_accounts SET monthly=50000; UPDATE project_limits SET daily=16380",
                "project's daily",
            ),
            (
                "UPDATE project_limits SET daily=50000; UPDATE spending_policy SET daily=16380",
                "all projects",
            ),
        ] {
            db.execute_batch(sql).unwrap();
            refused(&mut db, needle);
        }
        db.execute_batch("UPDATE spending_policy SET daily=16381")
            .unwrap();
        let held = reserve(&mut db, 41, LUNA, 1000).unwrap();
        // Use beyond the bound is never settled and pauses the account.
        let much = Tokens {
            input: 1_000_000,
            output: 1_000_000,
            ..Tokens::default()
        };
        assert_eq!(
            finish(&mut db, &held, LUNA, End::Used(much, None), None).unwrap(),
            None
        );
        refused(&mut db, "paused");
        // A provider's own sum counts when it is the higher one.
        db.execute_batch(
            "UPDATE api_accounts SET blocked='',monthly=900000;
             UPDATE project_limits SET daily=900000; UPDATE spending_policy SET daily=900000",
        )
        .unwrap();
        let few = Tokens {
            input: 1000,
            output: 100,
            ..Tokens::default()
        };
        for (said, cost) in [
            (Some(900), Some(900)),
            (Some(1), Some(150)),
            (Some(90_000), None),
        ] {
            let hold = reserve(&mut db, 41, LUNA, 1000).unwrap();
            let end = End::Used(few, said);
            assert_eq!(finish(&mut db, &hold, LUNA, end, None).unwrap(), cost);
        }
        // A new profile spends nothing at all.
        let mut fresh = Connection::open_in_memory().unwrap();
        Store::migrate(&mut fresh).unwrap();
        refused(&mut fresh, "is off");
    }
}
