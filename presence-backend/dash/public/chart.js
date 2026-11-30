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

export function createChart(svg, empty, slider, onInspect) {
  let series = [];
  let index = 0;
  let marker;
  let x;
  let y;
  let plotEnd;
  let plotStart = 38;

  function inspect(next) {
    index = next;
    slider.value = index;
    onInspect(series[0].points[index], series[1]?.points[index]);
    if (!marker) return;
    const px = x(index);
    marker.replaceChildren(shape("line", { x1: px, x2: px, y1: 12, y2: plotEnd, class: "cursor" }));
    for (const { style, points } of [...series].reverse()) {
      const { value } = points[index];
      if (value !== null) marker.append(shape("circle", { cx: px, cy: y(value), r: 4.5, class: style }));
    }
  }

  function draw() {
    const width = svg.clientWidth;
    if (!width || !series.length) return;
    const height = svg.clientHeight;
    const [current] = series;
    const values = series.flatMap(({ points }) => points.map(({ value }) => value).filter((value) => value !== null));
    empty.hidden = values.length > 0;
    slider.disabled = !values.length;
    marker = undefined;
    svg.replaceChildren();
    svg.setAttribute("viewBox", `0 0 ${width} ${height}`);
    if (!values.length) return;

    const max = Math.max(...values);
    const step = tickStep(max);
    const top = Math.max(step, Math.ceil(max / step) * step);
    plotStart = Math.max(31, axisNumber.format(top).length * 6 + 12);
    const right = width - 8;
    plotEnd = height - 24;
    x = (i) => plotStart + (right - plotStart) * i / (current.points.length - 1);
    y = (value) => plotEnd - (plotEnd - 12) * value / top;

    for (let value = 0; value <= top; value += step) {
      const py = y(value);
      svg.append(
        shape("line", { x1: plotStart, x2: right, y1: py, y2: py, class: "gridline" }),
        shape("text", { x: plotStart - 7, y: py + 4, "text-anchor": "end" }, axisNumber.format(value)),
      );
    }

    const last = current.points.length - 1;
    const positions = width >= 470 ? [0, Math.round(last / 3), Math.round(last * 2 / 3), last] : [0, last];
    for (const i of positions) {
      const anchor = i === 0 ? "start" : i === last ? "end" : "middle";
      svg.append(shape("text", { x: x(i), y: height - 5, "text-anchor": anchor }, shortDate.format(new Date(current.points[i].day))));
    }

    for (const { style, points } of [...series].reverse()) {
      let path = "";
      for (const [i, { value }] of points.entries()) {
        if (value === null) continue;
        const joined = i > 0 && points[i - 1].value !== null;
        path += `${joined ? "L" : "M"}${x(i)},${y(value)} `;
        if (!joined && (i === last || points[i + 1].value === null)) {
          svg.append(shape("circle", { cx: x(i), cy: y(value), r: 3.5, class: style }));
        }
      }
      svg.append(shape("path", { d: path, class: style }));
    }
    marker = shape("g", {});
    svg.append(marker);
    inspect(index);
  }

  function inspectPointer(event) {
    if (!marker) return;
    const bounds = svg.getBoundingClientRect();
    const last = series[0].points.length - 1;
    const i = Math.round((event.clientX - bounds.left - plotStart) * last / (bounds.width - 8 - plotStart));
    const next = Math.min(last, Math.max(0, i));
    if (next !== index) inspect(next);
  }

  svg.addEventListener("pointermove", (event) => {
    if (event.pointerType !== "touch") inspectPointer(event);
  });
  svg.addEventListener("pointerdown", inspectPointer);
  slider.addEventListener("input", () => inspect(Number(slider.value)));
  new ResizeObserver(draw).observe(svg);

  return {
    update(current, previous, reset) {
      series = [{ style: "current", points: current }];
      if (previous) series.push({ style: "previous", points: previous });
      marker = undefined;
      const last = current.length - 1;
      if (reset) index = Math.max(current.findLastIndex(({ value }) => value !== null), 0);
      else index = Math.min(index, last);
      slider.max = last;
      inspect(index);
      draw();
    },
  };
}
