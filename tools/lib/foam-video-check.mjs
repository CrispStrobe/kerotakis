/**
 * Exercise the file picker, actual decoder, two samples and the JSON export
 * in the existing Chrome gate. No camera, network or host codec install.
 * Generated rectangles only, never calibration data. Recreate with
 * ffmpeg -f lavfi -i color=c=gray:size=64x64:rate=4:duration=1 \
 *   -vf "drawbox=x=12:y=44:w=40:h=12:c=blue:t=fill,drawbox=x=12:y=28:w=40:h=16:c=white:t=fill,drawbox=x=12:y=6:w=40:h=22:c=white:t=fill:enable='gte(t,0.25)'" \
 *   -c:v libvpx -threads 1 -fflags +bitexact -flags:v +bitexact -an pair.webm
 */
export async function checkFoamVideo() {
  const data = "GkXfo59ChoEBQveBAULygQRC84EIQoKEd2VibUKHgQJChYECGFOAZwEAAAAAAAKDEU2bdLpNu4tTq4QVSalmU6yBoU27i1OrhBZUrmtTrIHGTbuMU6uEElTDZ1OsggETTbuMU6uEHFO7a1OsggJt7AEAAAAAAABZAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAVSalmoCrXsYMPQkBNgIRMYXZmV0GETGF2ZkSJiECPQAAAAAAAFlSua8iuAQAAAAAAAD/XgQFzxYgAAAAAAAAAAZyBACK1nIN1bmSIgQCGhVZfVlA4g4EBI+ODhA7msoDgkLCBQLqBQJqBAlWwhFW5gQESVMNn0HNzzWPAi2PFiAAAAAAAAAABZ8iYRaOHRU5DT0RFUkSHi0xhdmMgbGlidnB4Z8ihRaOIRFVSQVRJT05Eh5MwMDowMDowMS4wMDAwMDAwMDAAH0O2dUD/54EAo0CrgQAAgNAIAJ0BKkAAQAAARwiFhYiFhIgCAgNFBQv6r+AMAB/oH4q13/0f/oX/xzeN/7p1IGrn21eF+pqpAiFBJogvFGOHm1IRaKIIsfYRah1mZB1g/mlp///Cpcn//9iSb6X//2uLbyw+IaNIKaaaEgt99+VE/0gLCiAqdZDm39ri4c4XiB681VW8fXD9aneOBkm0ZMinNt9HnizqvcejKH0qUgNs9/B1b+gAo5yBAPoAkQIABRCsABgAGFgv9AEeY8JK/X8moQAAo5aBAfQA0QEABRCsABgAGFgv9AAIjoAAo5aBAu4A0QEABRCsABgAGFgv9AAIjoAAHFO7a5G7j7OBALeK94EB8YIBaPCBAw==";
  const dialog = document.querySelector("dialog[open]");
  const one = selector => dialog.querySelector(selector);
  const wait = async (test, what) => {
    const until = performance.now() + 10000;
    while (!test()) {
      if (performance.now() > until) throw Error("No " + what);
      await new Promise(resolve => setTimeout(resolve, 25));
    }
  };
  const write = (node, value, event = "input") => {
    node.value = String(value);
    node.dispatchEvent(new Event(event, { bubbles: true }));
  };
  one(".video-mode").closest("details").open = true;
  one(".video-mode").click();
  await wait(() => one(".ruler input[type=file]"), "video picker");
  const files = new DataTransfer();
  files.items.add(new File([Uint8Array.from(atob(data), c => c.charCodeAt(0))],
    "synthetic.webm", { type: "video/webm" }));
  const file = one(".ruler input[type=file]");
  file.files = files.files;
  file.dispatchEvent(new Event("change", { bubbles: true }));
  await wait(() => one(".place:enabled"), "decoded video");
  const [id, conditions] = dialog.querySelectorAll(".ruler input[type=text]");
  write(id, "synthetic");
  write(conditions, "fixed camera fixture");
  one(".ruler .pair:has(input[step=any]) button").click();
  for (const [t, foam, wet] of [[0, 28, "no"], [.25, 6, "yes"]]) {
    if (t) {
      write(one(".seek input[type=number]"), t, "change");
      await wait(() => one(".place:enabled") && !one("video").seeking && one("video").currentTime === t, "seek");
    }
    const fields = dialog.querySelectorAll(".level-input input");
    [6, 56, 44, foam].forEach((value, i) => { if (!fields[i].disabled) write(fields[i], value); });
    write(one(".ruler select"), wet, "change");
    await wait(() => one(".add-frame:enabled"), "valid levels");
    one(".add-frame").click();
    await wait(() => dialog.querySelectorAll(".entry").length === (t ? 2 : 1), "recorded row");
  }
  await wait(() => one(".save-trace:enabled") && dialog.querySelectorAll("figure circle").length >= 2, "aligned marks");
  let body;
  const click = HTMLAnchorElement.prototype.click;
  try {
    HTMLAnchorElement.prototype.click = function () { body = fetch(this.href).then(r => r.json()); };
    one(".save-trace").click();
  } finally {
    HTMLAnchorElement.prototype.click = click;
  }
  const { calibrated, model, observation, comparison } = await body;
  const first = model.points[0].seconds;
  return { calibrated, fits: dialog.scrollWidth <= dialog.clientWidth + 1,
    frames: observation.ruler.frames.length, heights: observation.points.map(p => p.heightCm),
    bracket: comparison.measured.rimIntervalS.map(t => t - first),
    matched: comparison.rows.length, volumeError: comparison.outsideRmseMl };
}
