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

const metrics = {
  active: { description: "Installs estimated from each day’s first-ping flags.", read: (day) => day.active },
  first: { description: "Pings flagged as the install’s first report, by UTC day.", read: (day) => day.first },
  pings: { description: "All analytics pings observed each UTC day.", read: (day) => day.pings },
  peak: { description: "Largest completed 10-minute ping bucket each UTC day.", read: (day) => day.peak?.pings ?? null },
};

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

function renderMetrics({ current, previous, comparable, peakComparable }) {
  const rows = [
    ["Average daily actives", current.averageActive, previous?.averageActive, comparable, decimal],
    ["First-reported installs", current.firstReports, previous?.firstReports, comparable, number],
    ["Peak 10-min pings", current.peak?.pings, previous?.peak?.pings, peakComparable, number],
    ["Total pings", current.pings, previous?.pings, comparable, number],
  ];
  $("metrics").replaceChildren(...rows.map(([label, value, baseline, canCompare, format]) => {
    const group = definition(label, count(value, format), "metric-value");
    if (previous) group.append(node("dd", comparison(value, baseline, canCompare), "metric-delta"));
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
  const metric = metrics[$("metric").value];
  $("metric-description").textContent = metric.description;
  const series = ({ points }) => points.map((point) => ({ day: point.day, value: metric.read(point) }));
  const current = series(window.current);
  const previous = window.previous ? series(window.previous) : null;
  $("previous-legend").hidden = !previous;
  $("chart-empty").textContent = previous ? "No observations in either period." : "No observations in this period.";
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

function renderInsights({ current, previous, comparable, versions }) {
  const observations = previous
    ? `${current.observedDays}/${days} current days and ${previous.observedDays}/${days} prior days had pings.`
    : `${current.observedDays}/${days} days had pings. The previous period falls outside the dashboard’s history.`;
  let activity = "The average uses days with pings.";
  if (comparable) {
    activity = `${count(current.averageActive, decimal)} daily actives on average, compared with ${count(previous.averageActive, decimal)} in the prior period.`;
  } else if (previous) {
    activity = "Day-level gaps prevent a like-for-like comparison. " + activity;
  }
  const busiest = current.peak
    ? `${count(current.peak.pings)} pings in the 10 minutes starting ${time(current.peak.at)}.`
    : "No completed 10-minute bucket was observed in this period.";
  const insights = [
    ["Days with telemetry", observations],
    ["Daily activity", activity],
    ["Busiest observed bucket", busiest],
  ];
  const leader = versions?.items[0];
  if (leader) {
    const change = leader.previousShare == null ? "" : ` (${signed.format((leader.share - leader.previousShare) * 100)} pp vs prior period)`;
    insights.push(["Most reported version", `${leader.category} accounted for ${percent.format(leader.share)} of daily first pings${change}.`]);
  }
  $("insights").replaceChildren(...insights.map(([label, message]) => definition(label, message)));
}

const platformNames = { windows: "Windows", linux: "Linux", macos: "macOS", other: "Other" };

function renderMix(box, mix, label, showComparison) {
  box.replaceChildren();
  if (!mix?.items.length) {
    box.append(node("p", mix ? "No daily first pings were observed in this period." : "This breakdown is unavailable in the current snapshot.", "mix-note"));
    return;
  }
  const headers = [label, "First pings", "Share"];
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
  const total = `${count(mix.total)} estimated daily first pings.`;
  let prior = "";
  if (showComparison) {
    prior = mix.items[0].previousShare == null ? " Prior-period share unavailable." : " Change in percentage points vs prior period.";
  }
  box.append(distribution, node("p", total + prior, "mix-note"));
}

function showWindow() {
  const window = snapshot.windows[days];
  for (const button of $("ranges").querySelectorAll("button")) {
    button.setAttribute("aria-pressed", String(Number(button.dataset.days) === days));
  }
  $("period").textContent = dateRange(window.current) + " UTC" + (window.previous ? ` · vs ${dateRange(window.previous)}` : " · retained history");
  renderMetrics(window);
  renderTrend(window, true);
  renderInsights(window);
  renderMix($("versions"), window.versions, "Version", Boolean(window.previous));
  renderMix($("platforms"), window.platforms, "Platform", Boolean(window.previous));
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

function renderRecent(data) {
  $("last-ping").textContent = data.latestPingAt ? `Latest observed ping · ${time(data.latestPingAt)}` : "No pings observed in retained data.";
  $("recent").replaceChildren(...[
    ["Pings · last 10 min", data.recent.pings10m],
    ["Pings · last hour", data.recent.pings1h],
    ["Actives · today UTC", data.today.active],
    ["10-min peak · 24 h", data.recent.last24h?.pings],
    ["10-min peak · 7 days", data.recent.last7d?.pings],
    ["10-min peak · 90 days", data.recent.last90d?.pings],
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
    if (!response.ok || !data.windows) throw new Error("Analytics unavailable");
    snapshot = data;
    $("report").hidden = false;
    showWindow();
    renderRecent(data);
    renderCalendar(data);
    setStatus(`Snapshot · ${time(data.at)}`);
  } catch {
    setStatus(snapshot ? `${failure} Showing snapshot from ${time(snapshot.at)}.` : failure, true);
  } finally {
    refresh.disabled = false;
  }
}

$("refresh").addEventListener("click", load);
$("ranges").addEventListener("click", (event) => {
  const button = event.target.closest("button");
  if (!button) return;
  days = Number(button.dataset.days);
  showWindow();
});
$("metric").addEventListener("change", () => renderTrend(snapshot.windows[days], false));
load();
