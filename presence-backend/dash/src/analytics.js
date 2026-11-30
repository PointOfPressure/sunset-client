// Aggregate anonymous first-ping flags and ping volume using one UTC snapshot boundary.
const MINUTE = 60_000;
const SLOT = 10 * MINUTE;
const DAY = 24 * 60 * MINUTE;
const RETENTION = 90 * DAY;
const RANGES = [7, 14, 30, 90];
const MIX_LIMIT = 501;

const dateKey = (ms) => new Date(ms).toISOString().slice(0, 10);
const instant = (seconds) => new Date(Number(seconds) * 1000).toISOString();
const startOf = (ms, step) => Math.floor(ms / step) * step;
const sqlDate = (ms) => `toDateTime(${ms / 1000})`;
const count = (value) => Number(value) || 0;

function windowSql(from, to) {
  return `timestamp >= ${sqlDate(from)} AND timestamp < ${sqlDate(to)}`;
}

// Cache a single snapshot for all ranges. Both halves of a mix comparison
// use the same query and include every category in their respective denominators.
export function queries(asOf) {
  const today = startOf(asOf, DAY);
  const oldest = Math.ceil((asOf - RETENTION) / DAY) * DAY;
  const mix = (column) => {
    const sums = RANGES.flatMap((days) => [
      [today - days * DAY, today, `current${days}`],
      ...(days < 90 ? [[today - 2 * days * DAY, today - days * DAY, `previous${days}`]] : []),
    ]).map(([from, to, name]) => `SUM(if(${windowSql(from, to)}, _sample_interval * double2, 0)) AS ${name}`);
    return `SELECT ${column} AS category, ${sums.join(", ")} FROM sunset_analytics ` +
      `WHERE ${windowSql(oldest, today)} AND double2 = 1 GROUP BY category LIMIT ${MIX_LIMIT}`;
  };
  return {
    recent: `SELECT SUM(if(timestamp >= ${sqlDate(asOf - SLOT)}, _sample_interval, 0)) AS ten, ` +
      `SUM(_sample_interval) AS hour, MAX(toUnixTimestamp(timestamp)) AS latest FROM sunset_analytics ` +
      `WHERE ${windowSql(asOf - 60 * MINUTE, asOf)}`,
    daily: "SELECT toUnixTimestamp(toStartOfInterval(timestamp, INTERVAL '1' DAY)) AS bucket, " +
      "SUM(_sample_interval) AS pings, SUM(_sample_interval * double2) AS active, " +
      "SUM(_sample_interval * double3) AS week, SUM(_sample_interval * double4) AS month, " +
      "SUM(_sample_interval * double5) AS first, MAX(toUnixTimestamp(timestamp)) AS latest " +
      `FROM sunset_analytics WHERE ${windowSql(oldest, asOf)} GROUP BY bucket`,
    slots: "SELECT toUnixTimestamp(toStartOfInterval(timestamp, INTERVAL '10' MINUTE)) AS bucket, SUM(_sample_interval) AS pings " +
      `FROM sunset_analytics WHERE ${windowSql(Math.ceil((asOf - RETENTION) / SLOT) * SLOT, startOf(asOf, SLOT))} GROUP BY bucket`,
    versions: mix("blob2"),
    platforms: mix("blob3"),
  };
}

function highest(peaks) {
  let result = null;
  for (const peak of peaks) {
    if (peak && (!result || peak.pings > result.pings || (peak.pings === result.pings && peak.at < result.at))) result = peak;
  }
  return result;
}

function period(points) {
  const observed = points.filter((point) => point.pings !== null);
  return {
    from: points[0].day,
    through: points.at(-1).day,
    observedDays: observed.length,
    peakDays: points.filter((point) => point.peak !== null).length,
    averageActive: observed.length ? observed.reduce((sum, point) => sum + point.active, 0) / observed.length : null,
    firstReports: observed.length ? observed.reduce((sum, point) => sum + point.first, 0) : null,
    pings: observed.length ? observed.reduce((sum, point) => sum + point.pings, 0) : null,
    peak: highest(points.map((point) => point.peak)),
    points,
  };
}

function distribution(rows, days, comparable) {
  if (!rows || rows.length >= MIX_LIMIT) return null;
  const entries = rows.map((row) => ({
    category: row.category,
    n: count(row[`current${days}`]),
    previous: count(row[`previous${days}`]),
  })).sort((a, b) => b.n - a.n || a.category.localeCompare(b.category));
  const total = entries.reduce((sum, row) => sum + row.n, 0);
  const previousTotal = entries.reduce((sum, row) => sum + row.previous, 0);
  const rowWithShares = ({ category, n, previous }) => ({
    category,
    n,
    share: n / total,
    previousShare: comparable && previousTotal ? previous / previousTotal : null,
  });
  const main = entries.filter((row) => row.n > 0).slice(0, 8);
  const remainder = entries.filter((row) => !main.includes(row));
  const otherCount = remainder.reduce((sum, row) => sum + row.n, 0);
  const otherPrevious = remainder.reduce((sum, row) => sum + row.previous, 0);
  const items = total ? main.map(rowWithShares) : [];
  if (total && (otherCount || (comparable && otherPrevious))) {
    items.push(rowWithShares({ category: null, n: otherCount, previous: otherPrevious }));
  }
  return { total, items };
}

function calendarTotals(days, oldest, today, start, next, field) {
  const periods = [];
  for (let from = start(oldest); from <= today; from = next(from)) {
    const end = next(from);
    const through = Math.min(end - DAY, today);
    let active = 0;
    let observedDays = 0;
    for (let day = Math.max(from, oldest); day <= through; day += DAY) {
      const row = days.get(day);
      if (!row) continue;
      observedDays++;
      active += count(row[field]);
    }
    periods.push({
      from: dateKey(from),
      through: dateKey(through),
      active: observedDays ? active : null,
      observedDays,
      days: (through - from) / DAY + 1,
      inProgress: end > today,
    });
  }
  return periods.reverse();
}

const monday = (day) => day - ((new Date(day).getUTCDay() + 6) % 7) * DAY;
const firstOfMonth = (day, offset = 0) => {
  const date = new Date(day);
  return Date.UTC(date.getUTCFullYear(), date.getUTCMonth() + offset, 1);
};

export function summarise({ recent, daily, slots, versions, platforms }, asOf) {
  const today = startOf(asOf, DAY);
  const oldest = Math.ceil((asOf - RETENTION) / DAY) * DAY;
  const dayRows = new Map(daily.map((row) => [Number(row.bucket) * 1000, row]));
  const peakByDay = new Map();
  const recentPeaks = { last24h: null, last7d: null, last90d: null };
  for (const row of slots ?? []) {
    const ms = Number(row.bucket) * 1000;
    const peak = { at: instant(row.bucket), pings: count(row.pings) };
    const day = startOf(ms, DAY);
    peakByDay.set(day, highest([peakByDay.get(day), peak]));
    recentPeaks.last90d = highest([recentPeaks.last90d, peak]);
    if (ms >= asOf - 7 * DAY) recentPeaks.last7d = highest([recentPeaks.last7d, peak]);
    if (ms >= asOf - DAY) recentPeaks.last24h = highest([recentPeaks.last24h, peak]);
  }

  const latest = Math.max(count(recent[0]?.latest), ...daily.map((row) => count(row.latest)));
  const dayPoint = (ms) => {
    const row = dayRows.get(ms);
    return {
      day: dateKey(ms),
      pings: row ? count(row.pings) : null,
      active: row ? count(row.active) : null,
      first: row ? count(row.first) : null,
      peak: peakByDay.get(ms) ?? null,
    };
  };
  const windows = Object.fromEntries(RANGES.map((days) => {
    // Current and previous are adjacent, equal-length windows of completed UTC days.
    const current = period(Array.from({ length: days }, (_, i) => dayPoint(today - (days - i) * DAY)));
    const previous = days === 90 ? null : period(Array.from({ length: days }, (_, i) => dayPoint(today - (2 * days - i) * DAY)));
    const comparable = current.observedDays === days && previous?.observedDays === days;
    return [days, {
      current,
      previous,
      comparable,
      peakComparable: comparable && current.peakDays === days && previous.peakDays === days,
      versions: distribution(versions, days, comparable),
      platforms: distribution(platforms, days, comparable),
    }];
  }));

  return {
    at: new Date(asOf).toISOString(),
    latestPingAt: latest ? instant(latest) : null,
    recent: {
      pings10m: count(recent[0]?.ten),
      pings1h: count(recent[0]?.hour),
      ...recentPeaks,
    },
    today: dayPoint(today),
    weekly: calendarTotals(dayRows, oldest, today, monday, (from) => from + 7 * DAY, "week"),
    monthly: calendarTotals(dayRows, oldest, today, firstOfMonth, (from) => firstOfMonth(from, 1), "month"),
    windows,
  };
}
