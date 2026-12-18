//! rustadmin.test — the database manager the Sites page links to.
//!
//! Two of our own tools were read for this page: DataBaseManager, a
//! console-driven MySQL manager with Schema, Query and Snapshot pages, and
//! rs-postgres, an egui PostgreSQL client with a connection form, a database
//! tree, a SQL editor and paged results with a CSV export.
//!
//! What came across is the shape of both: the three pages and the commands that
//! switch between them, a definition view that marks primary and foreign keys,
//! paged result grids, snapshots that can be rolled back, and the PostgreSQL
//! connection form with its tree and export. What could not come across is the
//! network clients: they stand on crates (a MySQL driver, sqlx) that this build
//! may not add, so the rows below come from a small sample schema kept in
//! memory and read by a tiny SELECT reader. See MECHANICS.md, section 15.

// ---------------------------------------------------------------------------
// Providers
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dialect {
    MySql,
    MariaDb,
    Postgres,
}

impl Dialect {
    pub fn label(self) -> &'static str {
        match self {
            Dialect::MySql => "MySQL",
            Dialect::MariaDb => "MariaDB",
            Dialect::Postgres => "PostgreSQL",
        }
    }

    /// The id of the service on the panel this provider speaks to.
    pub fn service_id(self) -> &'static str {
        match self {
            Dialect::MySql => "mysql",
            Dialect::MariaDb => "mariadb",
            Dialect::Postgres => "postgresql",
        }
    }

    pub fn user(self) -> &'static str {
        match self {
            Dialect::Postgres => "postgres",
            _ => "root",
        }
    }

    pub fn database(self) -> &'static str {
        match self {
            Dialect::Postgres => "rustenv",
            _ => "rustadmin",
        }
    }

    /// The databases the tree offers on the PostgreSQL side.
    pub fn databases(self) -> &'static [&'static str] {
        match self {
            Dialect::Postgres => &["rustenv", "postgres", "analytics"],
            _ => &["rustadmin", "mysql", "information_schema"],
        }
    }
}

// ---------------------------------------------------------------------------
// Schema
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Primary,
    Foreign(&'static str),
    Plain,
}

impl Key {
    pub fn badge(self) -> &'static str {
        match self {
            Key::Primary => "PK",
            Key::Foreign(_) => "FK",
            Key::Plain => "",
        }
    }

    pub fn note(self) -> &'static str {
        match self {
            Key::Primary => "primary key",
            Key::Foreign(to) => to,
            Key::Plain => "",
        }
    }
}

#[derive(Clone)]
pub struct Column {
    pub name: String,
    pub ty: String,
    pub key: Key,
}

#[derive(Clone)]
pub struct Relation {
    pub name: String,
    pub view: bool,
    /// For a view this is the SELECT it stands on; for a table, a short note.
    pub definition: String,
    pub columns: Vec<Column>,
    pub rows: Vec<Vec<String>>,
}

#[derive(Clone)]
pub struct Snapshot {
    pub name: String,
    pub label: String,
    pub total: usize,
    body: Vec<(usize, Vec<Vec<String>>)>,
}

pub struct Store {
    pub dialect: Dialect,
    pub relations: Vec<Relation>,
    pub snapshots: Vec<Snapshot>,
    next_snap_id: usize,
}

impl Store {
    pub fn new(dialect: Dialect) -> Self {
        let relations = match dialect {
            Dialect::Postgres => postgres_schema(),
            _ => mysql_schema(),
        };
        Store {
            dialect,
            relations,
            snapshots: Vec::new(),
            next_snap_id: 1,
        }
    }

    pub fn tables(&self) -> usize {
        self.relations.iter().filter(|r| !r.view).count()
    }

    pub fn views(&self) -> usize {
        self.relations.iter().filter(|r| r.view).count()
    }

    pub fn total_rows(&self) -> usize {
        self.relations.iter().map(|r| r.rows.len()).sum()
    }

    /// Take a snapshot of every relation's rows. Uses a monotonic counter so
    /// deleting an earlier snapshot never produces duplicate names.
    pub fn add_snapshot(&mut self) -> usize {
        let n = self.next_snap_id;
        self.next_snap_id += 1;
        let total = self.total_rows();
        let body: Vec<(usize, Vec<Vec<String>>)> = self
            .relations
            .iter()
            .enumerate()
            .map(|(i, r)| (i, r.rows.clone()))
            .collect();
        self.snapshots.push(Snapshot {
            name: format!("snap-{}", n),
            label: format!("{} tables, {} rows", self.tables(), total),
            total,
            body,
        });
        n
    }

    pub fn remove_snapshot(&mut self, zero_based: usize) -> Option<String> {
        if zero_based < self.snapshots.len() {
            Some(self.snapshots.remove(zero_based).name)
        } else {
            None
        }
    }

    /// Put the rows back the way they were when a snapshot was taken.
    pub fn restore(&mut self, zero_based: usize) -> Option<(String, usize)> {
        let snap = self.snapshots.get(zero_based)?.clone();
        for (i, rows) in &snap.body {
            if let Some(rel) = self.relations.get_mut(*i) {
                rel.rows = rows.clone();
            }
        }
        Some((snap.name, snap.total))
    }
}

fn col(name: &str, ty: &str, key: Key) -> Column {
    Column {
        name: name.to_string(),
        ty: ty.to_string(),
        key,
    }
}

fn rows(list: &[&[&str]]) -> Vec<Vec<String>> {
    list.iter()
        .map(|r| r.iter().map(|c| c.to_string()).collect())
        .collect()
}

fn mysql_schema() -> Vec<Relation> {
    vec![
        Relation {
            name: "users".to_string(),
            view: false,
            definition: "InnoDB, utf8mb4, 5 columns".to_string(),
            columns: vec![
                col("id", "int unsigned", Key::Primary),
                col("email", "varchar(190)", Key::Plain),
                col("name", "varchar(80)", Key::Plain),
                col("role", "varchar(20)", Key::Plain),
                col("created_at", "datetime", Key::Plain),
            ],
            rows: rows(&[
                &["1", "owner@example.test", "Sample Owner", "owner", "2026-01-04 09:12:33"],
                &["2", "admin@example.test", "Sample Admin", "admin", "2026-01-06 14:03:10"],
                &["3", "editor1@example.test", "Sample Editor A", "editor", "2026-02-01 08:44:02"],
                &["4", "editor2@example.test", "Sample Editor B", "editor", "2026-02-11 19:20:45"],
                &["5", "guest1@example.test", "Sample Guest A", "guest", "2026-03-02 11:05:18"],
                &["6", "guest2@example.test", "Sample Guest B", "guest", "2026-03-19 16:51:07"],
            ]),
        },
        Relation {
            name: "sessions".to_string(),
            view: false,
            definition: "InnoDB, utf8mb4, 4 columns".to_string(),
            columns: vec![
                col("id", "char(36)", Key::Primary),
                col("user_id", "int unsigned", Key::Foreign("users.id")),
                col("ip", "varchar(45)", Key::Plain),
                col("started_at", "datetime", Key::Plain),
            ],
            rows: rows(&[
                &["9f1c2a44", "1", "127.0.0.1", "2026-03-20 07:31:12"],
                &["7b2d8e01", "2", "127.0.0.1", "2026-03-20 08:02:55"],
                &["c40a71bd", "3", "::1", "2026-03-20 09:14:40"],
                &["1e5f60aa", "3", "::1", "2026-03-21 10:00:03"],
                &["88b3cd27", "5", "127.0.0.1", "2026-03-21 11:47:29"],
            ]),
        },
        Relation {
            name: "orders".to_string(),
            view: false,
            definition: "InnoDB, utf8mb4, 5 columns".to_string(),
            columns: vec![
                col("id", "bigint unsigned", Key::Primary),
                col("user_id", "int unsigned", Key::Foreign("users.id")),
                col("total", "decimal(12,2)", Key::Plain),
                col("status", "varchar(16)", Key::Plain),
                col("placed_at", "datetime", Key::Plain),
            ],
            rows: rows(&[
                &["1001", "1", "249000.00", "paid", "2026-03-01 10:11:00"],
                &["1002", "2", "1250000.00", "paid", "2026-03-02 13:27:41"],
                &["1003", "3", "89000.00", "pending", "2026-03-04 09:02:17"],
                &["1004", "1", "475000.00", "paid", "2026-03-09 18:45:52"],
                &["1005", "4", "62000.00", "refunded", "2026-03-12 08:19:06"],
                &["1006", "5", "310000.00", "pending", "2026-03-18 21:33:14"],
                &["1007", "2", "150000.00", "paid", "2026-03-22 12:08:38"],
            ]),
        },
        Relation {
            name: "active_users".to_string(),
            view: true,
            definition: "select id, email, name, role from users where role <> 'guest'".to_string(),
            columns: vec![
                col("id", "int unsigned", Key::Plain),
                col("email", "varchar(190)", Key::Plain),
                col("name", "varchar(80)", Key::Plain),
                col("role", "varchar(20)", Key::Plain),
            ],
            rows: rows(&[
                &["1", "owner@example.test", "Sample Owner", "owner"],
                &["2", "admin@example.test", "Sample Admin", "admin"],
                &["3", "editor1@example.test", "Sample Editor A", "editor"],
                &["4", "editor2@example.test", "Sample Editor B", "editor"],
            ]),
        },
    ]
}

fn postgres_schema() -> Vec<Relation> {
    vec![
        Relation {
            name: "accounts".to_string(),
            view: false,
            definition: "heap, public, 4 columns".to_string(),
            columns: vec![
                col("id", "serial", Key::Primary),
                col("email", "text", Key::Plain),
                col("plan", "text", Key::Plain),
                col("created_at", "timestamp", Key::Plain),
            ],
            rows: rows(&[
                &["1", "owner@example.test", "owner", "2026-01-04 09:12:33"],
                &["2", "admin@example.test", "team", "2026-01-06 14:03:10"],
                &["3", "editor1@example.test", "solo", "2026-02-01 08:44:02"],
                &["4", "editor2@example.test", "solo", "2026-02-11 19:20:45"],
                &["5", "guest2@example.test", "trial", "2026-03-19 16:51:07"],
            ]),
        },
        Relation {
            name: "invoices".to_string(),
            view: false,
            definition: "heap, public, 5 columns".to_string(),
            columns: vec![
                col("id", "serial", Key::Primary),
                col("account_id", "integer", Key::Foreign("accounts.id")),
                col("amount", "numeric(12,2)", Key::Plain),
                col("due_on", "date", Key::Plain),
                col("paid", "boolean", Key::Plain),
            ],
            rows: rows(&[
                &["9001", "1", "249000.00", "2026-03-31", "true"],
                &["9002", "2", "1250000.00", "2026-03-31", "true"],
                &["9003", "3", "89000.00", "2026-04-07", "false"],
                &["9004", "2", "150000.00", "2026-04-14", "false"],
                &["9005", "4", "62000.00", "2026-04-14", "false"],
            ]),
        },
        Relation {
            name: "jobs".to_string(),
            view: false,
            definition: "heap, public, 5 columns".to_string(),
            columns: vec![
                col("id", "bigserial", Key::Primary),
                col("queue", "text", Key::Plain),
                col("attempts", "smallint", Key::Plain),
                col("state", "text", Key::Plain),
                col("run_at", "timestamp", Key::Plain),
            ],
            rows: rows(&[
                &["70", "mail", "0", "queued", "2026-03-23 06:00:00"],
                &["71", "mail", "1", "queued", "2026-03-23 06:00:30"],
                &["72", "report", "3", "failed", "2026-03-23 06:05:00"],
                &["73", "report", "0", "queued", "2026-03-23 06:10:00"],
                &["74", "cleanup", "1", "done", "2026-03-23 05:00:00"],
                &["75", "cleanup", "1", "done", "2026-03-23 05:30:00"],
            ]),
        },
        Relation {
            name: "invoice_totals".to_string(),
            view: true,
            definition: "select account_id, sum(amount) as total from invoices group by account_id".to_string(),
            columns: vec![
                col("account_id", "integer", Key::Plain),
                col("total", "numeric", Key::Plain),
            ],
            rows: rows(&[
                &["1", "249000.00"],
                &["2", "1400000.00"],
                &["3", "89000.00"],
                &["4", "62000.00"],
            ]),
        },
    ]
}

// ---------------------------------------------------------------------------
// A very small SELECT reader (the sample schema stands in for a server)
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct Query {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub note: String,
}

impl Query {
    pub fn page_count(&self, per_page: usize) -> usize {
        if self.rows.is_empty() || per_page == 0 {
            1
        } else {
            self.rows.len().div_ceil(per_page)
        }
    }

    pub fn slice(&self, page: usize, per_page: usize) -> &[Vec<String>] {
        let start = (page * per_page).min(self.rows.len());
        let end = (start + per_page).min(self.rows.len());
        &self.rows[start..end]
    }
}

fn trim_name(s: &str) -> String {
    s.trim()
        .trim_matches(|c| c == '`' || c == '"' || c == '\'' || c == ',')
        .to_string()
}

fn tokens(sql: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    for c in sql.chars() {
        match quote {
            Some(q) => {
                cur.push(c);
                if c == q {
                    quote = None;
                }
            }
            None => {
                if c == '\'' || c == '"' || c == '`' {
                    quote = Some(c);
                    cur.push(c);
                } else if c.is_whitespace() {
                    if !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                    }
                } else {
                    cur.push(c);
                }
            }
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn like(hay: &str, pat: &str) -> bool {
    let starts = pat.starts_with('%');
    let ends = pat.ends_with('%');
    let inner = pat.trim_matches('%');
    match (starts, ends) {
        (true, true) => hay.contains(inner),
        (true, false) => hay.ends_with(inner),
        (false, true) => hay.starts_with(inner),
        (false, false) => hay == pat,
    }
}

fn cmp_ok(cell: &str, op: &str, lit: &str) -> bool {
    if op == "like" {
        return like(&cell.to_ascii_lowercase(), &lit.to_ascii_lowercase());
    }
    if let (Ok(a), Ok(b)) = (cell.parse::<f64>(), lit.parse::<f64>()) {
        return match op {
            "=" => a == b,
            "!=" | "<>" => a != b,
            ">" => a > b,
            "<" => a < b,
            ">=" => a >= b,
            "<=" => a <= b,
            _ => false,
        };
    }
    let a = cell.to_ascii_lowercase();
    let b = lit.to_ascii_lowercase();
    match op {
        "=" => a == b,
        "!=" | "<>" => a != b,
        ">" => a > b,
        "<" => a < b,
        ">=" => a >= b,
        "<=" => a <= b,
        _ => false,
    }
}

/// Run one SELECT against the sample schema: `select a, b from t [where col op
/// value] [order by col [asc|desc]] [limit n]`.
pub fn run_select(store: &Store, sql: &str) -> Result<Query, String> {
    let text = sql.trim().trim_end_matches(';').trim();
    let toks = tokens(text);
    if toks.is_empty() {
        return Err("there is nothing to run".to_string());
    }
    let low: Vec<String> = toks.iter().map(|t| t.to_ascii_lowercase()).collect();
    if low[0] != "select" {
        return Err(format!(
            "this page reads SELECT only; `{}` is not one",
            toks[0]
        ));
    }
    let from_at = match low.iter().position(|t| t == "from") {
        Some(i) => i,
        None => return Err("a SELECT needs FROM and a table name".to_string()),
    };

    let mut wanted: Vec<String> = Vec::new();
    for t in &toks[1..from_at] {
        for part in t.split(',') {
            let p = trim_name(part);
            if !p.is_empty() {
                wanted.push(p);
            }
        }
    }

    let rel_name = match toks.get(from_at + 1) {
        Some(t) => trim_name(t),
        None => return Err("no table name after FROM".to_string()),
    };
    let ri = match store
        .relations
        .iter()
        .position(|r| r.name.eq_ignore_ascii_case(&rel_name))
    {
        Some(i) => i,
        None => {
            return Err(format!(
                "ERROR 1146 (42S02): table `{}` is not in this schema",
                rel_name
            ))
        }
    };
    let rel = &store.relations[ri];

    let star = wanted.is_empty() || wanted.iter().any(|w| w == "*");
    let mut pick: Vec<usize> = Vec::new();
    if star {
        pick.extend(0..rel.columns.len());
    } else {
        for w in &wanted {
            match rel
                .columns
                .iter()
                .position(|c| c.name.eq_ignore_ascii_case(w))
            {
                Some(i) => pick.push(i),
                None => {
                    return Err(format!(
                        "ERROR 1054 (42S22): unknown column `{}` in `{}`",
                        w, rel.name
                    ))
                }
            }
        }
    }

    let mut filter: Option<(usize, String, String)> = None;
    let mut order: Option<(usize, bool)> = None;
    let mut limit: Option<usize> = None;

    let mut i = from_at + 2;
    while i < low.len() {
        match low[i].as_str() {
            "where" => {
                let (c, op, lit) = match (low.get(i + 1), low.get(i + 2), toks.get(i + 3)) {
                    (Some(c), Some(op), Some(lit)) => (c.clone(), op.clone(), trim_name(lit)),
                    _ => return Err("WHERE wants a column, an operator and a value".to_string()),
                };
                let ci = match rel.columns.iter().position(|x| x.name.eq_ignore_ascii_case(&c)) {
                    Some(x) => x,
                    None => return Err(format!("ERROR 1054 (42S22): unknown column `{}`", c)),
                };
                filter = Some((ci, op, lit));
                i += 4;
            }
            "order" => {
                if low.get(i + 1).map(|s| s.as_str()) != Some("by") {
                    return Err("ORDER must be followed by BY".to_string());
                }
                let c = match low.get(i + 2) {
                    Some(c) => c.clone(),
                    None => return Err("ORDER BY wants a column".to_string()),
                };
                let ci = match rel.columns.iter().position(|x| x.name.eq_ignore_ascii_case(&c)) {
                    Some(x) => x,
                    None => return Err(format!("ERROR 1054 (42S22): unknown column `{}`", c)),
                };
                let dir = low.get(i + 3).map(|s| s.as_str()).unwrap_or("");
                order = Some((ci, dir == "desc"));
                i += if dir == "desc" || dir == "asc" { 4 } else { 3 };
            }
            "limit" => {
                let n = match low.get(i + 1) {
                    Some(n) => n,
                    None => return Err("LIMIT wants a number".to_string()),
                };
                limit = Some(
                    n.parse::<usize>()
                        .map_err(|_| format!("LIMIT wants a number, not `{}`", n))?,
                );
                i += 2;
            }
            other => {
                return Err(format!(
                    "`{}` is not something this reader knows; try WHERE, ORDER BY or LIMIT",
                    other
                ))
            }
        }
    }

    let mut hits: Vec<usize> = (0..rel.rows.len()).collect();
    if let Some((ci, op, lit)) = &filter {
        hits.retain(|r| cmp_ok(&rel.rows[*r][*ci], op, lit));
    }
    if let Some((ci, desc)) = order {
        hits.sort_by(|a, b| {
            let x = &rel.rows[*a][ci];
            let y = &rel.rows[*b][ci];
            let o = match (x.parse::<f64>(), y.parse::<f64>()) {
                (Ok(p), Ok(q)) => p.partial_cmp(&q).unwrap_or(std::cmp::Ordering::Equal),
                _ => x.to_ascii_lowercase().cmp(&y.to_ascii_lowercase()),
            };
            if desc {
                o.reverse()
            } else {
                o
            }
        });
    }
    if let Some(n) = limit {
        hits.truncate(n);
    }

    let columns: Vec<String> = pick.iter().map(|c| rel.columns[*c].name.clone()).collect();
    let out: Vec<Vec<String>> = hits
        .iter()
        .map(|r| pick.iter().map(|c| rel.rows[*r][*c].clone()).collect())
        .collect();
    let note = format!(
        "{} {} · {} rows",
        if rel.view { "view" } else { "table" },
        rel.name,
        out.len()
    );
    Ok(Query {
        columns,
        rows: out,
        note,
    })
}

/// The result grid as comma separated text, for the Copy CSV button.
pub fn to_csv(q: &Query) -> String {
    let mut out = String::new();
    out.push_str(&q.columns.join(","));
    out.push('\n');
    for r in &q.rows {
        let cells: Vec<String> = r
            .iter()
            .map(|c| {
                if c.contains(',') || c.contains('"') {
                    format!("\"{}\"", c.replace('"', "\"\""))
                } else {
                    c.clone()
                }
            })
            .collect();
        out.push_str(&cells.join(","));
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn like_supports_contains_prefix_suffix_and_exact() {
        let store = Store::new(Dialect::MySql);
        let q = run_select(&store, "select email from users where email like '%admin%'").unwrap();
        assert_eq!(q.rows.len(), 1);
        assert_eq!(q.rows[0][0], "admin@example.test");

        let q2 = run_select(&store, "select email from users where email like 'owner%'").unwrap();
        assert_eq!(q2.rows.len(), 1);

        let q3 = run_select(&store, "select email from users where email like '%.test'").unwrap();
        assert_eq!(q3.rows.len(), 6);

        let q4 = run_select(&store, "select role from users where role like 'owner'").unwrap();
        assert_eq!(q4.rows.len(), 1);
    }

    #[test]
    fn snapshot_names_remain_unique_after_delete() {
        let mut store = Store::new(Dialect::MySql);
        assert_eq!(store.add_snapshot(), 1);
        assert_eq!(store.add_snapshot(), 2);
        assert_eq!(store.remove_snapshot(0), Some("snap-1".to_string()));
        assert_eq!(store.add_snapshot(), 3);
        let names: Vec<&str> = store.snapshots.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, vec!["snap-2", "snap-3"]);
    }
}
