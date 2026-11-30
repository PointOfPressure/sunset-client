import { createChart } from "./chart.js";

const $ = (id) => document.getElementById(id);
const number = new Intl.NumberFormat("en-GB", { maximumFractionDigits: 0 });
const decimal = new Intl.NumberFormat("en-GB", { maximumFractionDigits: 1 });
const percent = new Intl.NumberFormat("en-GB", { style: "percent", maximumFractionDigits: 0 });
const percentChange = new Intl.NumberFormat("en-GB", { style: "percent", maximumFractionDigits: 1 });
const signedPercent =new Intl.NumberFormat("en-GB", { style: "percent", maximumFractionDigits: 1, signDisplay: "exceptZero" });
const signedPoints = new Intl.NumberFormat("en-GB", { minimumFractionDigits: 1, maximumFractionDigits: 1, signDisplay: "exceptZero" });
const dayMonth = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short", timeZone: "UTC" });
const weekday = new Intl.DateTimeFormat("en-GB", { weekday: "short", day: "numeric", month: "short", timeZone: "UTC" });
const weekdayLong = new Intl.DateTimeFormat("en-GB", { weekday: "long", day: "numeric", month: "long", timeZone: "UTC" });
const weekdayName = new Intl.DateTimeFormat("en-GB", { weekday: "long", timeZone: "UTC" });
const monthName = new Intl.DateTimeFormat("en-GB", { month: "long", year: "numeric", timeZone: "UTC" });
const timestamp = new Intl.DateTimeFormat("en-GB", {
  day: "numeric", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit", timeZone: "UTC",
});
const clock = new Intl.DateTimeFormat("en-GB", {
  weekday: "short", day: "numeric", month: "short", hour: "2-digit", minute: "2-digit", timeZone: "UTC",
});

const VIEWS = {
  launches: {
    description: "Installations that started Sunset. Each one counts once per UTC day, week and month.",
    unit: "user-days",
    calendar: "Weekly and monthly users",
    calendarDescription: "Unique installations that started Sunset in each UTC week (Monday to Sunday) and month.",
    empty: "No launch reports in this period.",
  },
  pings: {
    description: "Activity in a world, from pings sent on joining and about every 10 minutes while playing.",
    unit: "in-world user-days",
    calendar: "Weekly and monthly in-world users",
    calendarDescription: "Unique installations that joined a world in each UTC week (Monday to Sunday) and month.",
    empty: "No in-world reports in this period.",
  },
};

const CHARTS = {
  launches: {
    users: { title: "Daily users", unit: "users", description: "Installations that started Sunset each UTC day.", read: (day) => day.active },
  },
  pings: {
    active: { title: "In-world users per day", unit: "users", description: "Installations that joined a world each UTC day.", read: (day) => day.active },
    hours: {
      title: "Play hours per day", unit: "h", description: "Each ping stands for about 10 minutes in a world.",
      read: (day) => day.pings == null ? null : day.pings / 6, format: decimal,
    },
    peak: {
      title: "Peak concurrent players per day", unit: "players", description: "The busiest completed 10-minute bucket of each day, in pings.",
      read: (day) => day.peak?.pings ?? null, empty: "No completed 10-minute buckets in this period.",
    },
    pings: { title: "Pings per day", unit: "pings", description: "Join and 10-minute pings received each UTC day.", read: (day) => day.pings },
  },
};

let stream = "launches";
let days = 7;
let snapshot;

function node(tag, content, className) {
  const element = document.createElement(tag);
  if (content !== undefined && content !== null) element.append(...[content].flat());
  if (className) element.className = className;
  return element;
}

const count = (value, format = number) => value == null ? "—" : format.format(value);
const average = (value) => value == null ? "—" : (value < 10 ? decimal : number).format(value);
const parse = (value) => new Date(value);
const time = (value) => `${timestamp.format(parse(value))} UTC`;
const sameYear = (value) => parse(value).getUTCFullYear() === parse(snapshot.at).getUTCFullYear();

function range(from, through) {
  const [a, b] = [parse(from), parse(through)];
  const year = sameYear(through) ? "" : ` ${b.getUTCFullYear()}`;
  if (from === through) return dayMonth.format(a) + year;
  if (a.getUTCMonth() === b.getUTCMonth() && a.getUTCFullYear() === b.getUTCFullYear()) {
    return `${a.getUTCDate()}–${dayMonth.format(b)}${year}`;
  }
  return `${dayMonth.format(a)} – ${dayMonth.format(b)}${year}`;
}
const periodRange = ({ from, through }) => range(from, through);

// A relative change, or null when the periods can't be compared.
function change(value, baseline, comparable = true) {
  if (!comparable || value == null || baseline == null || baseline === 0) return null;
  return (value - baseline) / baseline;
}

function delta(ratio, against) {
  if (ratio === null) return null;
  const direction = Math.abs(ratio) < 0.005 ? "flat" : ratio > 0 ? "up" : "down";
  const arrow = { up: "▲", down: "▼", flat: "■" }[direction];
  return node("span", `${arrow} ${direction === "flat" ? "No change" : signedPercent.format(ratio)} vs ${against}`, `delta ${direction}`);
}

function table(headers, className) {
  const result = node("table", undefined, className);
  const row = result.createTHead().insertRow();
  for (const label of headers) {
    const th = node("th", label);
    th.scope = "col";
    row.append(th);
  }
  return result;
}

function tableRow(body, label, values) {
  const row = body.insertRow();
  const heading = node("th", label);
  heading.scope = "row";
  row.append(heading);
  for (const value of values) row.insertCell().append(value ?? "—");
  return row;
}

// The most recent completed calendar period with reports, and the one before it.
function lastComplete(periods) {
  const i = periods.findIndex((item) => !item.inProgress && item.active != null);
  if (i < 0) return {};
  const latest = periods[i];
  const before = periods[i + 1];
  const full = (item) => item && item.observedDays === item.days;
  return { latest, before, comparable: full(latest) && full(before) };
}

function busiest(points, read) {
  const observed = points.filter((point) => read(point) != null);
  if (observed.length < 2) return null;
  const sorted = [...observed].sort((a, b) => read(b) - read(a) || a.day.localeCompare(b.day));
  return { high: sorted[0], low: sorted.at(-1) };
}

// Weekday pattern over at least four weeks of reports.
function weekdayPattern(points, read) {
  const observed = points.filter((point) => read(point) != null);
  if (observed.length < 28) return null;
  const sums = Array.from({ length: 7 }, () => ({ total: 0, n: 0 }));
  for (const point of observed) {
    const slot = sums[parse(point.day).getUTCDay()];
    slot.total += read(point);
    slot.n++;
  }
  const overall = observed.reduce((sum, point) => sum + read(point), 0) / observed.length;
  if (!overall) return null;
  let best = null;
  for (const [day, { total, n }] of sums.entries()) {
    if (n && (!best || total / n > best.mean)) best = { day, mean: total / n };
  }
  const name = weekdayName.format(new Date(Date.UTC(2023, 0, 1 + best.day)));
  return { name, lift: best.mean / overall - 1 };
}

const platformNames = { windows: "Windows", linux: "Linux", macos: "macOS", other: "Other OS" };
const categoryName = (category, kind) => category === null ? (kind === "version" ? "Other versions" : "Other")
  : kind === "platform" ? platformNames[category] ?? category : category;

function tile(label, value, note, change) {
  const group = node("div");
  group.append(node("dt", label), node("dd", value, "metric-value"));
  if (change) group.append(node("dd", change));
  if (note) group.append(node("dd", note, "metric-note"));
  return group;
}

function renderMetrics(window) {
  const { current, previous, comparable } = window;
  const prior = previous && `previous ${days} days`;
  let tiles;
  if (stream === "launches") {
    const data = snapshot.launches;
    const week = lastComplete(data.weekly);
    const month = data.monthly.find((item) => item.active != null);
    const lastMonth = month && data.monthly[data.monthly.indexOf(month) + 1];
    tiles = [
      tile("Daily users", average(current.averageActive), `Average, ${periodRange(current)}`,
        delta(change(current.averageActive, previous?.averageActive, comparable), prior)),
      tile("Weekly users", count(week.latest?.active), week.latest ? `Week of ${periodRange(week.latest)}` : "No completed week yet",
        delta(change(week.latest?.active, week.before?.active, week.comparable), "week before")),
      tile("Monthly users", count(month?.active),
        month ? `${monthName.format(parse(month.from))}${month.inProgress ? " so far" : ""}` +
          (lastMonth?.active != null ? ` · ${monthName.format(parse(lastMonth.from)).split(" ")[0]}: ${count(lastMonth.active)}` : "")
          : "No reports yet"),
      tile("Today so far", count(data.today.active), "UTC day in progress"),
    ];
  } else {
    const hours = current.pings == null ? null : current.pings / 6 / current.observedDays;
    const previousHours = previous?.pings == null ? null : previous.pings / 6 / previous.observedDays;
    const perUser = current.pings && current.averageActive
      ? current.pings * 10 / current.points.reduce((sum, point) => sum + (point.active ?? 0), 0) : null;
    tiles = [
      tile("Playing now", `≈ ${count(snapshot.recent.pings10m)}`, "Pings in the last 10 minutes"),
      tile("In-world users", average(current.averageActive), `Daily average, ${periodRange(current)}`,
        delta(change(current.averageActive, previous?.averageActive, comparable), prior)),
      tile("Play time", hours == null ? "—" : `${average(hours)} h`,
        perUser ? `Per day · ≈ ${number.format(perUser)} min per in-world user` : "Per day",
        delta(change(hours, previousHours, comparable), prior)),
      tile("Peak concurrent", `≈ ${count(current.peak?.pings)}`,
        current.peak ? `${clock.format(parse(current.peak.at))} UTC` : "No completed 10-minute buckets",
        delta(change(current.peak?.pings, previous?.peak?.pings, window.peakComparable), prior)),
    ];
  }
  $("metrics").replaceChildren(...tiles);
}

function trendSentence(subject, current, previous, comparable) {
  const avg = average(current.averageActive);
  if (current.averageActive == null) return null;
  const ratio = change(current.averageActive, previous?.averageActive, comparable);
  if (ratio === null) {
    return [node("strong", `${subject} averaged ${avg} a day`), ` over ${current.observedDays} day${current.observedDays === 1 ? "" : "s"} with reports.`];
  }
  const word = Math.abs(ratio) < 0.005 ? "held steady" : ratio > 0 ? `rose ${percentChange.format(ratio)}` : `fell ${percentChange.format(-ratio)}`;
  return [node("strong", `${subject} ${word}`), `: ${avg} a day, against ${average(previous.averageActive)} over ${periodRange(previous)}.`];
}

function mixSentence(window) {
  const lead = (mix, kind) => {
    const item = mix?.items.find((entry) => entry.category !== null);
    if (!item) return null;
    const shift = item.previousShare == null ? "" : `, ${signedPoints.format((item.share - item.previousShare) * 100)} pts`;
    return `${categoryName(item.category, kind)} (${percent.format(item.share)}${shift})`;
  };
  const parts = [lead(window.versions, "version"), lead(window.platforms, "platform")].filter(Boolean);
  if (!parts.length) return null;
  return [node("strong", "Most common: "), `${parts.join(" and ")} of ${VIEWS[stream].unit}.`];
}

function renderInsights(window) {
  const { current, previous, comparable } = window;
  const lines = [];
  const read = (point) => point.active;
  if (stream === "launches") {
    lines.push(trendSentence("Daily users", current, previous, comparable));
    const week = lastComplete(snapshot.launches.weekly).latest;
    if (week && week.observedDays === week.days && week.active) {
      const inWeek = snapshot.launches.windows[90].current.points.filter((point) => point.day >= week.from && point.day <= week.through);
      const userDays = inWeek.reduce((sum, point) => sum + (point.active ?? 0), 0);
      if (userDays) {
        lines.push([node("strong", `A weekly user started Sunset on ${decimal.format(userDays / week.active)} of 7 days`), ` in the week of ${periodRange(week)}.`]);
      }
    }
  } else {
    lines.push(trendSentence("In-world users", current, previous, comparable));
    if (current.pings) {
      lines.push([node("strong", `≈ ${number.format(current.pings / 6)} hours played`), ` over ${periodRange(current)}.`]);
    }
    const launched = snapshot.launches.windows[days].current.points;
    let joined = 0;
    let started = 0;
    for (const [i, point] of current.points.entries()) {
      if (point.active != null && launched[i]?.active) {
        joined += point.active;
        started += launched[i].active;
      }
    }
    // Clients from before launch reporting still ping, so only show a share that can be one.
    if (started && joined <= started) {
      lines.push([node("strong", `${percent.format(joined / started)} of daily users joined a world`), " on days with both kinds of report."]);
    }
    if (current.firstReports) {
      lines.push([node("strong", `${count(current.firstReports)} installation${current.firstReports === 1 ? "" : "s"}`), " sent their first ping ever."]);
    }
  }
  const spread = busiest(current.points, read);
  if (spread && read(spread.high) !== read(spread.low)) {
    lines.push([node("strong", `Busiest day: ${weekday.format(parse(spread.high.day))} (${count(read(spread.high))})`),
      `. Quietest: ${weekday.format(parse(spread.low.day))} (${count(read(spread.low))}).`]);
  }
  const pattern = weekdayPattern(current.points, read);
  if (pattern && pattern.lift >= 0.05) {
    lines.push([node("strong", `${pattern.name}s are busiest`), `, ${percent.format(pattern.lift)} above the daily average.`]);
  }
  lines.push(mixSentence(window));
  const items = lines.filter(Boolean).map((line) => node("li", line));
  $("insights").replaceChildren(...items);
  $("insights").parentElement.hidden = !items.length;
}

let chartRows = { current: [], previous: null, metric: null };

function describeDay(i) {
  const { current, previous, metric } = chartRows;
  const format = metric.format ?? number;
  const point = current[i];
  const before = previous?.[i];
  const value = (entry) => entry.value === null ? "No reports" : `${format.format(entry.value)} ${metric.unit}`;
  const content = [node("strong", weekday.format(parse(point.day))), node("span", [node("i", undefined, "swatch current"), value(point)])];
  let text = `${weekdayLong.format(parse(point.day))}: ${value(point)}.`;
  if (before) {
    content.push(node("span", [node("i", undefined, "swatch previous"), `${weekday.format(parse(before.day))}: ${value(before)}`], "previous-value"));
    text += ` ${weekdayLong.format(parse(before.day))}: ${value(before)}.`;
    const ratio = change(point.value, before.value);
    if (ratio !== null) {
      content.push(delta(ratio, "previous"));
      text += ` ${signedPercent.format(ratio)}.`;
    }
  }
  return { content, text };
}

const chart = createChart({
  area: $("plot-area"), svg: $("plot"), tooltip: $("tooltip"), empty: $("chart-empty"), live: $("chart-live"), describe: describeDay,
});

function renderTrend(window) {
  const metrics = CHARTS[stream];
  const metric = stream === "launches" ? metrics.users : metrics[$("metric").value];
  const series = ({ points }) => points.map((point) => ({ day: point.day, value: metric.read(point) }));
  const current = series(window.current);
  // A previous period without any reports adds nothing to read, so leave it out entirely.
  const before = window.previous ? series(window.previous) : null;
  const previous = before?.some(({ value }) => value !== null) ? before : null;
  const observed = current.filter(({ value }) => value !== null);
  const mean = observed.length ? observed.reduce((sum, { value }) => sum + value, 0) / observed.length : null;
  const format = metric.format ?? number;
  chartRows = { current, previous, metric };

  const plotted = observed.length || previous?.some(({ value }) => value !== null);
  document.querySelector(".chart-legend").hidden = !plotted;
  $("activity-title").textContent = metric.title;
  $("metric-description").textContent = metric.description;
  $("current-legend").textContent = periodRange(window.current);
  $("previous-legend").hidden = !previous;
  if (previous) $("previous-legend").lastElementChild.textContent = periodRange(window.previous);
  $("average-legend").hidden = mean === null;
  $("average-legend").lastElementChild.textContent = `Average ${mean === null ? "" : format.format(mean)}`;
  $("chart-empty").textContent = metric.empty ?? VIEWS[stream].empty;
  for (const heading of document.querySelectorAll("[data-previous]")) heading.hidden = !previous;
  chart.update(current, previous, mean);

  const body = $("daily-table");
  body.replaceChildren();
  for (const [i, point] of [...current.entries()].reverse()) {
    const cells = [count(point.value, format)];
    if (previous) cells.push(weekday.format(parse(previous[i].day)), count(previous[i].value, format));
    tableRow(body, weekday.format(parse(point.day)), cells);
  }
}

function renderMix(box, mix, kind, window) {
  box.replaceChildren();
  if (!mix?.items.length) {
    box.append(node("p", mix ? VIEWS[stream].empty : "Breakdown unavailable.", "mix-note"));
    return;
  }
  const compare = window.comparable;
  const headers = [kind === "version" ? "Version" : "Platform", "Per day", "Share"];
  if (compare) headers.push("vs prior");
  const result = table(headers, `mix-table${compare ? "" : " no-compare"}`);
  const body = result.createTBody();
  const daysWithReports = Math.max(1, window.current.observedDays);
  for (const { category, n, share, previousShare } of mix.items) {
    const track = node("span", node("span"), "share-track");
    track.firstChild.style.width = `${share * 100}%`;
    track.setAttribute("aria-hidden", "true");
    const cells = [average(n / daysWithReports), node("span", [node("span", percent.format(share), "share-value"), track])];
    if (compare) {
      if (previousShare == null) cells.push("—");
      else {
        // Share moves are neutral: an old version losing share is expected, not bad news.
        const points = (share - previousShare) * 100;
        cells.push(Math.abs(points) < 0.05 ? "0.0 pts" : `${signedPoints.format(points)} pts`);
      }
    }
    tableRow(body, categoryName(category, kind), cells);
  }
  box.append(result);
}

function renderMixNote(window) {
  const mix = window.versions ?? window.platforms;
  const unit = VIEWS[stream].unit;
  $("mix-description").hidden = !mix?.total;
  let text = mix ? `${count(mix.total)} ${unit} over ${window.current.observedDays} day${window.current.observedDays === 1 ? "" : "s"} with reports. ` : "";
  text += "Per day is the average number of installations.";
  if (window.previous) {
    text += window.comparable
      ? ` “vs prior” is the change in share since ${periodRange(window.previous)}, in percentage points.`
      : " Share changes need reports on every day of both periods.";
  }
  $("mix-description").textContent = text;
}

function calendarLabel(item, kind) {
  if (kind === "Month") return `${monthName.format(parse(item.from))}${item.inProgress ? " (so far)" : ""}`;
  return item.inProgress ? `This week (from ${dayMonth.format(parse(item.from))})` : periodRange(item);
}

function renderCalendar(data) {
  const blocks = [["Week", data.weekly], ["Month", data.monthly]].map(([kind, periods]) => {
    const block = node("div");
    block.append(node("h3", `${kind === "Week" ? "Weekly" : "Monthly"} ${stream === "launches" ? "users" : "in-world users"}`));
    if (!periods.length) {
      block.append(node("p", VIEWS[stream].empty, "mix-note"));
      return block;
    }
    const history = table([kind, "Users", "Change", "Days with reports"]);
    history.setAttribute("aria-label", `${kind}ly ${stream === "launches" ? "users" : "in-world users"}`);
    const body = history.createTBody();
    for (const [i, item] of periods.entries()) {
      const older = periods[i + 1];
      const full = (entry) => entry && !entry.inProgress && entry.observedDays === entry.days;
      const shift = full(item) && full(older) ? change(item.active, older.active) : null;
      const daysCell = node("span", `${item.observedDays} of ${item.days}`, !item.inProgress && item.observedDays < item.days ? "caution" : undefined);
      tableRow(body, calendarLabel(item, kind), [
        count(item.active),
        shift === null ? "—" : node("span", signedPercent.format(shift), `shift ${shift > 0 ? "up" : shift < 0 ? "down" : "flat"}`),
        daysCell,
      ]);
    }
    block.append(history);
    return block;
  });
  $("calendar").replaceChildren(...blocks);
}

function renderCoverage(window) {
  const { current, previous } = window;
  // With no reports at all, the chart's empty message already says so.
  const any = current.observedDays || previous?.observedDays;
  const gaps = any && (current.observedDays < days || (previous && previous.observedDays < days));
  $("coverage").hidden = !gaps;
  if (!gaps) return;
  const part = (label, period) => `${label} has reports on ${period.observedDays} of ${days} days`;
  const parts = [
    current.observedDays < days && part(periodRange(current), current),
    previous && previous.observedDays < days && part(periodRange(previous), previous),
  ].filter(Boolean);
  let text = `${parts.join("; ")}. Averages use days with reports`;
  text += previous ? ", and changes against the previous period are hidden." : ".";
  $("coverage").textContent = text;
}

function showWindow() {
  const launched = stream === "launches";
  const data = launched ? snapshot.launches : snapshot;
  const window = data.windows[days];
  const view = VIEWS[stream];
  for (const button of $("streams").querySelectorAll("button")) {
    button.setAttribute("aria-pressed", String(button.dataset.stream === stream));
  }
  for (const button of $("ranges").querySelectorAll("button")) {
    button.setAttribute("aria-pressed", String(Number(button.dataset.days) === days));
  }
  $("view-description").textContent = view.description;
  $("history-note").hidden = !launched || Boolean(data.latestAt);
  $("history-note").textContent = "No launch reports yet. User counts start once clients with launch reporting are in use; the Pings view covers older clients.";
  $("metric").hidden = launched;
  $("calendar-title").textContent = view.calendar;
  $("calendar-description").textContent = view.calendarDescription;
  renderMetrics(window);
  renderInsights(window);
  renderCoverage(window);
  renderTrend(window);
  renderMix($("versions"), window.versions, "version", window);
  renderMix($("platforms"), window.platforms, "platform", window);
  renderMixNote(window);
  renderCalendar(data);
  const latest = launched ? snapshot.launches.latestAt : snapshot.latestPingAt;
  const report = launched ? "launch report" : "ping";
  $("last-event").textContent = latest ? `Last ${report}: ${time(latest)}` : `No ${report} in retained data.`;
}

function renderHealth(health) {
  const ingest = health.ingest.ok ? `Ingest reachable · ${health.ingest.ms} ms` : "Ingest check failed";
  const analytics = {
    available: "Analytics available",
    partial: "Some analytics unavailable",
    unavailable: "Analytics unavailable",
  }[health.analytics];
  $("pipeline").hidden = false;
  $("health").replaceChildren(
    node("span", ingest, health.ingest.ok ? "healthy" : "caution"),
    node("span", analytics, health.analytics === "available" ? "healthy" : "caution"),
  );
}

function setStatus(message, caution = false) {
  $("status").textContent = message;
  $("status").className = caution ? "caution" : "muted";
}

async function load() {
  const refresh = $("refresh");
  refresh.disabled = true;
  setStatus("Loading analytics…");
  let failure = "Couldn’t load analytics. Try Refresh.";
  try {
    const response = await fetch("/api/stats", { cache: "no-cache", signal: AbortSignal.timeout(15_000) });
    if (response.status === 401 || response.status === 403 || response.redirected) {
      failure = "Dashboard access expired. Reload the page to sign in.";
      throw new Error(failure);
    }
    const data = await response.json();
    if (data.health) renderHealth(data.health);
    if (!response.ok || !data.windows || !data.launches) throw new Error("Analytics unavailable");
    snapshot = data;
  } catch {
    setStatus(snapshot ? `${failure} Showing data from ${time(snapshot.at)}.` : failure, true);
    return;
  } finally {
    refresh.disabled = false;
  }
  // A rendering failure is a dashboard bug, not a network problem: report it as one.
  try {
    $("report").hidden = false;
    showWindow();
    setStatus(`Updated ${time(snapshot.at)}`);
  } catch (error) {
    console.error(error);
    setStatus("Couldn’t display these analytics. See the browser console.", true);
  }
}

$("refresh").addEventListener("click", load);
$("streams").addEventListener("click", (event) => {
  const button = event.target.closest("button");
  if (!button || button.dataset.stream === stream) return;
  stream = button.dataset.stream;
  showWindow();
});
$("ranges").addEventListener("click", (event) => {
  const button = event.target.closest("button");
  if (!button) return;
  days = Number(button.dataset.days);
  showWindow();
});
$("metric").addEventListener("change", () => renderTrend(snapshot.windows[days]));
load();
