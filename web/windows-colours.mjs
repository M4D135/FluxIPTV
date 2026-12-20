// What the Mac application keeps for the look of its screens, and the Windows one with it
// (David, 18/12: « ajoute les réglages du Mac qui manquent à Windows »): the colours of each kind of
// title (VideoClubTheme.swift), what a theme dresses (FluxThemeScope), and the shade laid over the
// picture of a title (SelectionShade.swift). No page here: the tests read it as it is.

/** What a new install of the Windows application keeps. */
export const lookDefaults = { themeScope: "everywhere", shade: "none", sleeves: "on", backdrops: "on", panelGlint: "glint",
  colours_movie: "neo90", colours_series: "neo90", colours_live: "neo90" };

/** Wall, wood, accent and second colour, from 0 to 1. */
export const colourThemes = {
  neo90: { title: "Néo 80–90", subtitle: "Néon cyan et rose · bois foncé · VHS", palette: [[.12, .055, .20], [.29, .13, .085], [.08, .86, .96], [.97, .19, .55]] },
  midnight: { title: "Cinéma de minuit", subtitle: "Graphite · velours · lumière bleue", palette: [[.055, .07, .105], [.13, .15, .18], [.36, .66, 1], [.47, .22, .45]] },
  vintage70: { title: "Années 70", subtitle: "Noyer · ambre · orange brûlé", palette: [[.27, .15, .075], [.44, .24, .095], [1, .64, .23], [.75, .23, .11]] },
  artDeco: { title: "Palace Art déco", subtitle: "Laiton · vert bouteille · lignes dorées", palette: [[.045, .17, .14], [.12, .19, .16], [.95, .73, .32], [.28, .63, .49]] },
  zen: { title: "Scandinave", subtitle: "Chêne · pierre · lumière naturelle", palette: [[.34, .37, .39], [.60, .46, .29], [.90, .80, .65], [.40, .63, .62]] },
  future: { title: "Futur néon", subtitle: "Titane · indigo · lumière froide", palette: [[.075, .10, .21], [.23, .28, .39], [.38, .83, 1], [.51, .31, 1]] },
};
export const rgb = colour => "rgb(" + colour.map(part => Math.round(part * 255)).join(",") + ")";
/** The colours of a kind of title: « neo90 » for what a later version would have kept. */
export function coloursOf(prefs, kind) {
  return (Object.hasOwn(colourThemes, prefs["colours_" + kind]) ? colourThemes[prefs["colours_" + kind]] : colourThemes.neo90).palette;
}

export const themeScopes = { everywhere: "Le dock et les fenêtres", dock: "Le dock seulement", windows: "Les fenêtres seulement" };
/** The theme of the dock and that of the windows, from the one chosen and what it dresses. The glass
    of the application is already that of « Verre », and a window cannot do without a plate as the
    icons of « Sans fond » do: both keep it. */
export function scoped(theme, scope) {
  return { dock: scope === "windows" ? "glass" : theme,
    windows: scope === "dock" || theme === "floating" ? "glass" : theme };
}

export const shades = { none: "Automatique", light: "Léger", medium: "Moyen", strong: "Fort" };
const strengths = { none: 0, light: .4, medium: .7, strong: 1 };
const clamp = (value, least, most) => Math.min(most, Math.max(least, value));
/** How much black is laid by how bright the picture comes out, from 0 to 1. A lighter level lays
    less, but never so little that white text stops being read on a sky by day. */
export function shadeOf(name) {
  const strength = strengths[name] ?? 0;
  const floored = (black, light, ceiling) => ceiling && light > ceiling ? Math.max(black, 1 - ceiling / light) : black;
  return {
    strength, tint: .34 + .36 * (1 - strength), spread: .5 * strength, foot: .58 * strength, hold: name === "strong" ? .58 : .79,
    side: light => floored(strength * clamp(.16 + .9 * (light - .3), .16, .62), light, { light: .5, medium: .42 }[name]),
    head: light => floored(strength * clamp(.08 + .8 * (light - .3), .08, .5), light, { light: .6, medium: .55 }[name]),
  };
}
