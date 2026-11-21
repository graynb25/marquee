// Unsigned community sample for the Marquee QuickJS host.
// It exposes two Creative Commons clips and makes no network request.

const SINTEL_ITEM = {
  id: "community-sample:sintel-trailer",
  title: "Sintel trailer",
  year: 2010,
  kind: "clip",
  overview:
    "The trailer for the Blender Foundation's open movie, used as a CC BY playback sample.",
  runtimeSec: 52,
  artworkUrl: "",
  licenseLabel: "CC BY 3.0 - Blender Foundation",
  licenseUrl: "https://creativecommons.org/licenses/by/3.0/",
  sourcePage: "https://media.w3.org/2010/05/sintel/",
  streamUrl: "https://media.w3.org/2010/05/sintel/trailer.mp4",
  sourceName: "W3C media examples"
};

const FLOWER_ITEM = {
  id: "community-sample:flower",
  title: "Flower",
  year: 0,
  kind: "clip",
  overview:
    "A short CC0 video from MDN Web Docs, kept as the smallest playback smoke source.",
  runtimeSec: 30,
  artworkUrl: "",
  licenseLabel: "CC0 1.0 - MDN Web Docs",
  licenseUrl: "https://creativecommons.org/publicdomain/zero/1.0/",
  sourcePage:
    "https://developer.mozilla.org/en-US/docs/Web/HTML/Element/video",
  streamUrl:
    "https://interactive-examples.mdn.mozilla.net/media/cc0-videos/flower.mp4",
  sourceName: "MDN Web Docs"
};

const ITEMS = [SINTEL_ITEM, FLOWER_ITEM];

function publicItem(item) {
  return {
    id: item.id,
    title: item.title,
    year: item.year,
    kind: item.kind,
    overview: item.overview,
    runtimeSec: item.runtimeSec,
    artworkUrl: item.artworkUrl,
    licenseLabel: item.licenseLabel,
    licenseUrl: item.licenseUrl,
    sourcePage: item.sourcePage
  };
}

function itemById(id) {
  const wanted = String(id || "");
  return ITEMS.find((item) => item.id === wanted);
}

globalThis.marquee = {
  "catalog.list"() {
    return { items: ITEMS.map(publicItem) };
  },

  "catalog.search"(args) {
    const query = String((args && args.query) || "")
      .trim()
      .toLowerCase();
    const matches = query
      ? ITEMS.filter((item) =>
          [item.title, item.overview, item.sourceName, item.licenseLabel]
            .join(" ")
            .toLowerCase()
            .includes(query)
        )
      : ITEMS;
    return { items: matches.map(publicItem) };
  },

  "metadata.get"(args) {
    const item = itemById(args && args.id);
    if (!item) {
      const error = new Error("That item is not in the community sample.");
      error.code = "NOT_FOUND";
      throw error;
    }
    return publicItem(item);
  },

  "stream.resolve"(args) {
    const item = itemById(args && args.id);
    if (!item) {
      const error = new Error("That item is not in the community sample.");
      error.code = "NOT_FOUND";
      throw error;
    }
    return {
      id: item.id,
      url: item.streamUrl,
      kind: "mp4",
      licenseLabel: item.licenseLabel,
      licenseUrl: item.licenseUrl,
      sourcePage: item.sourcePage,
      sourceName: item.sourceName
    };
  }
};

try {
  if (storage.get("announced") !== "1") {
    storage.set("announced", "1");
    log.info("Community sample ready with 2 Creative Commons clips.");
  }
} catch (error) {
  log.warn("The community sample could not record its first-run notice.");
}
