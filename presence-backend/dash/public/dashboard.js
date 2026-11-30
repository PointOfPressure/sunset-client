import { createChart } from "./chart.js";

const $ = (id) => document.getElementById(id);
const number = new Intl.NumberFormat("en-GB", { maximumFractionDigits: 0 });
const decimal = new Intl.NumberFormat("en-GB", { maximumFractionDigits: 1 });
const percent = new Intl.NumberFormat("en-GB", { style: "percent", maximumFractionDigits: 1 });
const signed = new Intl.NumberFormat("en-GB", { maximumFractionDigits: 1, signDisplay: "exceptZero" });
const signedPercent = new Intl.NumberFormat("en-GB", { style: "percent", maximumFractionDigits: 1, signDisplay: "exceptZero" });
const shortDate = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short", timeZone: "UTC" });
const fullDate = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short", year: "numeric", timeZone: "UTC" });
const timestamp = new Intl.DateTimeFormat("en-GB", {
  day: "numeric", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit", timeZone: "UTC",
});

const pingMetrics = {
  active: { label: "Daily in-world installs", read: (day) => day.active },
  pings: { label: "Pings by day", read: (day) => day.pings },
  peak: { label: "Daily peak of 10-minute pings", empty: "No completed 10-minute buckets in this view.", read: (day) => day.peak?.pings ?? null },
};

let stream = "launches";
let days = 7;
let snapshot;

function node(tag, content, className) {
  const element = document.createElement(tag);
  if (content !== undefined) element.textContent = content;
  if (className) element.className = className;
  return element;
}

const count = (value, format = number) => value == null ? "—" : format.format(value);
const date = (value, format = fullDate) => format.format(new Date(value));
const time = (value) => `${date(value, timestamp)} UTC`;
const dateRange = ({ from, through }) => `${date(from, from.slice(0, 4) === through.slice(0, 4) ? shortDate : fullDate)} – ${date(through)}`;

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
  for (const value of values) row.insertCell().append(value);
  return row;
}

function definition(label, value, className) {
  const group = node("div");
  group.append(node("dt", label), node("dd", value, className));
  return group;
}

function comparison(value, baseline, comparable) {
  if (!comparable || value == null || baseline == null) return "Comparison unavailable";
  if (value === baseline) return "Unchanged from prior period";
  if (baseline === 0) return `${signed.format(value)} vs prior period (0)`;
  return `${signedPercent.format((value - baseline) / baseline)} vs prior period`;
}

function renderMetrics(data, { current, previous, comparable }) {
  const launched = stream === "launches";
  const busiestDay = current.points.reduce((best, point) =>
    point.active != null && (!best || point.active > best.active) ? point : best, null);
  const rows = launched ? [
    ["Launched today", data.today.active, number, "UTC day to date"],
    ["Daily average", current.averageActive, decimal, previous && comparison(current.averageActive, previous.averageActive, comparable)],
    ["Busiest day", busiestDay?.active, number, busiestDay && date(busiestDay.day)],
  ] : [
    ["Pings in period", current.pings, number, previous && comparison(current.pings, previous.pings, comparable)],
    ["Peak 10-min pings", current.peak?.pings, number, current.peak && time(current.peak.at)],
    ["Avg. in-world installs", current.averageActive, decimal, previous && comparison(current.averageActive, previous.averageActive, comparable)],
  ];
  $("metrics").replaceChildren(...rows.map(([label, value, format, note]) => {
    const group = definition(label, count(value, format), "metric-value");
    if (note) group.append(node("dd", note, "metric-delta"));
    return group;
  }));
}

function inspectDay(current, previous) {
  const label = (point) => point.value === null ? "No observation" : count(point.value);
  const format = (point, name) => {
    const item = node("span");
    item.append(`${name} · ${date(point.day, shortDate)} · `, node("strong", label(point)));
    return item;
  };
  const values = [format(current, "Current")];
  let description = `Current ${date(current.day)}, ${label(current)}.`;
  if (previous) {
    values.push(format(previous, "Previous"));
    description += ` Previous ${date(previous.day)}, ${label(previous)}.`;
  }
  $("day-values").replaceChildren(...values);
  $("inspect-day").setAttribute("aria-valuetext", description);
}
const chart = createChart($("plot"), $("chart-empty"), $("inspect-day"), inspectDay);

function renderTrend(window, reset) {
  const metric = stream === "launches"
    ? { label: "Daily launched installs", read: (day) => day.active }
    : pingMetrics[$("metric").value];
  $("activity-title").textContent = metric.label;
  const series = ({ points }) => points.map((point) => ({ day: point.day, value: metric.read(point) }));
  const current = series(window.current);
  const previous = window.previous ? series(window.previous) : null;
  $("previous-legend").hidden = !previous;
  $("chart-empty").textContent = stream === "launches" ? "No launch reports in this view." : metric.empty || "No in-world reports in this view.";
  for (const heading of document.querySelectorAll("[data-previous]")) heading.hidden = !previous;
  chart.update(current, previous, reset);
  const values = $("daily-table");
  values.replaceChildren();
  for (const [i, point] of current.entries()) {
    const cells = [count(point.value)];
    if (previous) cells.push(date(previous[i].day), count(previous[i].value));
    tableRow(values, date(point.day), cells);
  }
}

const platformNames = { windows: "Windows", linux: "Linux", macos: "macOS", other: "Other" };

function renderMix(box, mix, label, showComparison) {
  box.replaceChildren();
  const source = stream === "launches" ? "daily launch reports" : "daily first pings";
  if (!mix?.items.length) {
    box.append(node("p", mix ? `No ${source} in this period.` : "Breakdown unavailable.", "mix-note"));
    return;
  }
  const headers = [label, "Reports", "Share"];
  if (showComparison) headers.push("Change (pp)");
  const distribution = table(headers, "mix-table");
  const body = distribution.createTBody();
  for (const { category, n, share, previousShare } of mix.items) {
    const shareCell = node("span");
    const track = node("span", undefined, "share-track");
    const bar = node("span");
    bar.style.width = `${share * 100}%`;
    track.setAttribute("aria-hidden", "true");
    track.append(bar);
    shareCell.append(node("span", percent.format(share), "share-value"), track);
    const name = category === null ? "Other versions" :
      label === "Platform" && Object.hasOwn(platformNames, category) ? platformNames[category] : category;
    const cells = [count(n), shareCell];
    if (showComparison) cells.push(previousShare === null ? "—" : signed.format((share - previousShare) * 100));
    tableRow(body, name, cells);
  }
  const total = `${count(mix.total)} estimated ${source}.`;
  let prior = "";
  if (showComparison) {
    prior = mix.items[0].previousShare == null ? " Prior-period share unavailable." : " Change in percentage points vs prior period.";
  }
  box.append(distribution, node("p", total + prior, "mix-note"));
}

function showWindow() {
  const launched = stream === "launches";
  const data = launched ? snapshot.launches : snapshot;
  const window = data.windows[days];
  for (const button of $("streams").querySelectorAll("button")) {
    button.setAttribute("aria-pressed", String(button.dataset.stream === stream));
  }
  for (const button of $("ranges").querySelectorAll("button")) {
    button.setAttribute("aria-pressed", String(Number(button.dataset.days) === days));
  }
  $("overview-title").textContent = launched ? "Sunset launches" : "In-world activity";
  $("view-description").textContent = launched
    ? "Estimated installs that started the Sunset client, counted once per UTC day."
    : "Anonymous pings sent about every 10 minutes while playing.";
  $("history-note").hidden = !launched || Boolean(data.latestAt);
  $("history-note").textContent = "Launch history begins when clients with launch reporting send their first report.";
  $("metric").hidden = launched;
  $("period").textContent = dateRange(window.current) + " UTC" + (window.previous ? ` · vs ${dateRange(window.previous)}` : " · retained history");
  $("coverage").textContent = window.comparable ? "" :
    `${window.current.observedDays} of ${days} selected days have reports` +
    (window.previous ? ` · ${window.previous.observedDays} of ${days} previous days` : "") + ". Averages use days with reports.";
  $("coverage").hidden = window.comparable;
  $("mix-description").textContent = launched
    ? "Share of daily launch reports. An install can contribute on multiple days."
    : "Share of daily first pings. An install can contribute on multiple days.";
  $("calendar-description").textContent = launched
    ? "Launches count an install once per UTC week or month."
    : "In-world installs are counted once per UTC week or month.";
  renderMetrics(data, window);
  renderTrend(window, true);
  renderMix($("versions"), window.versions, "Version", Boolean(window.previous));
  renderMix($("platforms"), window.platforms, "Platform", Boolean(window.previous));
  renderCalendar(data);
  renderRecent(launched);
}

function renderCalendar(data) {
  const blocks = [["Weeks", data.weekly], ["Months", data.monthly]].map(([label, periods]) => {
    const block = node("div");
    const history = table(["Period", "Actives", "Days with pings"]);
    history.setAttribute("aria-label", `${label} activity`);
    const body = history.createTBody();
    for (const item of periods) {
      const name = `${dateRange(item)}${item.inProgress ? " (to date)" : ""}`;
      tableRow(body, name, [count(item.active), `${item.observedDays}/${item.days}`]);
    }
    block.append(node("h3", label), history);
    return block;
  });
  $("calendar").replaceChildren(...blocks);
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

function renderRecent(launched) {
  const latest = launched ? snapshot.launches.latestAt : snapshot.latestPingAt;
  const report = launched ? "launch report" : "in-world ping";
  $("last-event").textContent = latest ? `Last ${report} · ${time(latest)}` : `No ${report} in retained data.`;
  $("recent").hidden = launched;
  if (launched) return;
  $("recent").replaceChildren(...[
    ["Pings in last 10 min", snapshot.recent.pings10m],
    ["Pings in last hour", snapshot.recent.pings1h],
    ["In-world installs today (UTC)", snapshot.today.active],
  ].map(([label, value]) => definition(label, count(value))));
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
    $("report").hidden = false;
    showWindow();
    setStatus(`Snapshot · ${time(data.at)}`);
  } catch {
    setStatus(snapshot ? `${failure} Showing snapshot from ${time(snapshot.at)}.` : failure, true);
  } finally {
    refresh.disabled = false;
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
$("metric").addEventListener("change", () => renderTrend(snapshot.windows[days], false));
load();
