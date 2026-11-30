// Daily line chart: the selected period, an optional previous period aligned day by day, and the
// selected period's average. Hover, tap or the arrow keys pick a day; `describe` returns its tooltip.
const SVG_NS = "http://www.w3.org/2000/svg";
const axisNumber = new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 });
const shortDate = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short", timeZone: "UTC" });

function shape(name, attributes, label) {
  const node = document.createElementNS(SVG_NS, name);
  for (const [key, value] of Object.entries(attributes)) node.setAttribute(key, value);
  if (label !== undefined) node.textContent = label;
  return node;
}

function tickStep(max) {
  const target = Math.max(1, max / 4);
  const scale = 10 ** Math.floor(Math.log10(target));
  return scale * [1, 2, 2.5, 5, 10].find((step) => step * scale >= target);
}

export function createChart({ area, svg, tooltip, empty, live, describe }) {
  let series = [];
  let average = null;
  let index = 0;
  let marker;
  let x;
  let y;
  let plotStart = 38;
  let plotEnd = 0;
  let right = 0;
  let showing = false;

  const last = () => series[0].points.length - 1;
  const hasValues = () => series.some(({ points }) => points.some(({ value }) => value !== null));

  function place() {
    if (!marker || !showing) {
      tooltip.hidden = true;
      marker?.replaceChildren();
      return;
    }
    const px = x(index);
    marker.replaceChildren(shape("line", { x1: px, x2: px, y1: 8, y2: plotEnd, class: "cursor" }));
    for (const { style, points } of [...series].reverse()) {
      const { value } = points[index];
      if (value !== null) marker.append(shape("circle", { cx: px, cy: y(value), r: 4.5, class: `${style} focus` }));
    }
    const { content } = describe(index);
    tooltip.replaceChildren(...content);
    tooltip.hidden = false;
    const width = area.clientWidth;
    const box = tooltip.offsetWidth;
    const left = px + 14 + box <= width ? px + 14 : Math.max(0, px - 14 - box);
    tooltip.style.left = `${left}px`;
  }

  function select(next, announce = false) {
    index = Math.min(last(), Math.max(0, next));
    showing = true;
    place();
    if (announce) live.textContent = describe(index).text;
  }

  function hide() {
    showing = false;
    place();
  }

  function draw() {
    const width = svg.clientWidth;
    if (!width || !series.length) return;
    const height = svg.clientHeight;
    const values = series.flatMap(({ points }) => points.map(({ value }) => value).filter((value) => value !== null));
    empty.hidden = values.length > 0;
    marker = undefined;
    svg.replaceChildren();
    svg.setAttribute("viewBox", `0 0 ${width} ${height}`);
    if (!values.length) {
      tooltip.hidden = true;
      return;
    }

    const max = Math.max(...values);
    const step = tickStep(max);
    const top = Math.max(step, Math.ceil(max / step) * step);
    plotStart = Math.max(31, axisNumber.format(top).length * 6 + 12);
    right = width - 10;
    plotEnd = height - 24;
    const n = last();
    x = (i) => plotStart + (right - plotStart) * (n ? i / n : 0.5);
    y = (value) => plotEnd - (plotEnd - 10) * value / top;

    for (let value = 0; value <= top; value += step) {
      const py = y(value);
      svg.append(
        shape("line", { x1: plotStart, x2: right, y1: py, y2: py, class: "gridline" }),
        shape("text", { x: plotStart - 7, y: py + 4, "text-anchor": "end" }, axisNumber.format(value)),
      );
    }

    // Label as many days as fit, always including the most recent one.
    const every = Math.max(1, Math.ceil((n + 1) / Math.max(2, Math.floor((right - plotStart) / 70))));
    for (let i = n; i >= 0; i -= every) {
      const anchor = i === n ? "end" : i === 0 ? "start" : "middle";
      svg.append(shape("text", { x: x(i), y: height - 5, "text-anchor": anchor }, shortDate.format(new Date(series[0].points[i].day))));
    }

    if (average !== null) {
      const py = y(average);
      svg.append(shape("line", { x1: plotStart, x2: right, y1: py, y2: py, class: "average" }));
    }

    const dots = n <= 31;
    for (const { style, points } of [...series].reverse()) {
      let path = "";
      for (const [i, { value }] of points.entries()) {
        if (value === null) continue;
        const joined = i > 0 && points[i - 1].value !== null;
        path += `${joined ? "L" : "M"}${x(i)},${y(value)} `;
        const alone = !joined && (i === n || points[i + 1].value === null);
        if (dots || alone) svg.append(shape("circle", { cx: x(i), cy: y(value), r: style === "current" ? 3 : 2.25, class: style }));
      }
      svg.append(shape("path", { d: path, class: style }));
    }
    marker = shape("g", {});
    svg.append(marker);
    place();
  }

  function pointer(event) {
    if (!marker) return;
    const bounds = svg.getBoundingClientRect();
    const scale = bounds.width / svg.clientWidth || 1;
    const i = Math.round((event.clientX - bounds.left - plotStart * scale) * last() / ((right - plotStart) * scale));
    select(i);
  }

  svg.addEventListener("pointermove", pointer);
  svg.addEventListener("pointerdown", pointer);
  area.addEventListener("pointerleave", (event) => {
    if (event.pointerType !== "touch" && document.activeElement !== area) hide();
  });
  area.addEventListener("focus", () => hasValues() && select(index, true));
  area.addEventListener("blur", hide);
  area.addEventListener("keydown", (event) => {
    if (!series.length || !hasValues()) return;
    const moves = { ArrowLeft: index - 1, ArrowRight: index + 1, Home: 0, End: last() };
    if (!(event.key in moves)) {
      if (event.key === "Escape") hide();
      return;
    }
    event.preventDefault();
    select(moves[event.key], true);
  });
  new ResizeObserver(draw).observe(svg);

  return {
    update(current, previous, mean) {
      series = [{ style: "current", points: current }];
      if (previous) series.push({ style: "previous", points: previous });
      average = mean;
      index = Math.max(current.findLastIndex(({ value }) => value !== null), 0);
      showing = false;
      marker = undefined;
      draw();
    },
  };
}
