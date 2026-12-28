---
name: EcoSim
description: Forest green, parchment, and brass interfaces for ecological restoration.
colors:
  forest-deep: "#14291c"
  forest-light: "#26452f"
  brass: "#c9a326"
  parchment: "#eee4cc"
  parchment-light: "#f6eeda"
  parchment-dark: "#d4c4a3"
  ink: "#2b2117"
  leaf: "#7fa84a"
  water: "#4f8dbd"
typography:
  display:
    fontFamily: "Federant, Georgia, serif"
  body:
    fontFamily: "Alegreya, Georgia, Palatino Linotype, Palatino, serif"
    fontWeight: 400
  bevy-body:
    fontFamily: "Alegreya"
    fontWeight: 400
rounded:
  control: "3px"
spacing:
  sidebar-inset-x: "17px"
  sidebar-inset-y: "15px"
components:
  control:
    backgroundColor: "{colors.parchment-dark}"
    textColor: "{colors.ink}"
    rounded: "{rounded.control}"
    height: "34px"
---

# Design System: EcoSim

## Overview

**Creative North Star: “The Restoration Workbench”**

EcoSim keeps its established forest-green, parchment, and brass workbench around an open ecological landscape. The native Bevy presentation now renders a top-down 3D terrain with gentle relief, softly modeled habitat assets, water, and wildlife. Its stylized-naturalistic GLB models use embedded outdoor PBR materials; they bring ecological conditions into view while leaving the workbench controls plain and readable.

The landscape is a projection of the deterministic ecological world. Plant forms and animal presence follow simulation snapshots, while wind, water, and animal motion are presentation effects. The Vue interface remains a separate established surface with its own type and panel styling.

**Key Characteristics:**
- Forest-green grounds and warm parchment work surfaces frame a detailed landscape.
- Brass marks rules, pressed controls, and the selected terrain outline.
- Ecological state determines visible habitat and wildlife; presentation motion does not alter simulation results.

## Colors

Forest green, warm parchment, and muted brass define the workbench; leaf and water colors distinguish ecological information and map overlays.

### Primary
- **Forest Deep**: Main dark ground and dark control bars. The Bevy renderer uses a measured sRGB value close to the shared token.
- **Brass**: Rules, pressed control states, and the selected terrain outline. The browser canvas focus indicator uses its separately sourced light-brass value.

### Secondary
- **Forest Light**: Selected sidebar tools and overlays, with light parchment text.
- **Leaf**: Vegetation identity and ecological recovery information.
- **Water**: Water metrics and moisture information.

### Neutral
- **Parchment**: Main work surfaces and controls.
- **Light Parchment**: Text and highlights on dark green surfaces.
- **Dark Parchment**: Bevy panel edging and inactive controls.
- **Ink**: Text on parchment surfaces.

## Typography

**Display Font:** Federant (Vue wordmark and headings; Georgia fallback)
**Body Font:** Alegreya (Vue; Georgia and Palatino fallbacks)
**Bevy Font:** Alegreya, embedded as a regular font file.

**Character:** Federant lends the legacy Vue interface its display voice; Alegreya carries reading text. The Bevy workbench embeds Alegreya only and does not use Federant.

### Hierarchy
- **Display** (regular, 31px in Bevy): EcoSim workbench title.
- **Title** (regular, 19px in Bevy): Inspector heading.
- **Body** (regular, 14–16px in Bevy): Controls and supporting copy.
- **Label** (regular, 11–12px in Bevy): Section labels and compact status.

## Layout

The Bevy workbench has a fixed 235px sidebar with 17px horizontal and 15px vertical insets. At the 900 × 600 minimum window, sidebar contents scroll vertically; a 52px minimum-height top bar sits over the landscape, and a 275px inspector rests at lower right. The landscape occupies the remaining center area. Playback controls stay in the top bar; restoration tools and ecological overlays stay beside the map. The browser canvas fills its host and has no CSS layout for the native Bevy canvas UI.

## Elevation & Depth

The interface frame uses parchment surfaces, dark-green grounds, and thin borders. The landscape gains depth from a PBR terrain mesh with modest height variation, a procedural sky that lights the shade, directional sunlight with soft shadows, soil relief made in code, and authored vegetation and animal models. The Habitat view has a slight warm grade; the Vitality, Moisture and Pollution overlays use plain ground and no grade, so that their colours stay comparable. Water and foliage use restrained motion. The Vue interface retains its own inset rules and selective panel shadows when extending those surfaces.

## Shapes

Bevy workbench buttons use a 3px radius and thin parchment-dark borders. Panels are simple rectangular surfaces with brass or parchment edging. The world uses adjoining terrain hexes with gently varied surfaces rather than tall separated pillars; a fine brass outline marks the selected tile. The Vue skin has its own broader shape language, including 8–14px panels, pill chips, and ornate image frames. Match the surface being extended.

## Components

### Buttons
- **Shape:** Bevy controls have a 3px radius and 34–38px height.
- **Primary:** Parchment fill, ink text, fine parchment-dark border, and 9px horizontal inset.
- **Hover / Active:** Inactive sidebar controls change from dark parchment / ink to parchment / forest text on hover. Pressed controls use brass. Selected sidebar tools and overlays use light forest with parchment text. Inactive top-bar controls use deep forest and switch to light forest when active.
- **Focus:** The browser canvas has a 2px inset outline in light brass (#d9b96a). Individual Bevy buttons do not have a separate CSS focus outline; their states are rendered in the canvas.
- **Playback:** Pause changes to Resume when paused; speed choices and Save/Load share the compact top-bar treatment.

### Cards / Containers
- **Sidebar:** Parchment surface, 235px wide, vertically scrollable.
- **Inspector:** Parchment surface at lower right, 275px wide, minimum 160px high.
- **Top bar:** Dark forest surface with brass border; holds day, ecological metrics, playback, speed, and save/load controls.

### Navigation

Restoration tools and ecological overlays are persistent sidebar rows. Inactive controls use dark parchment and ink; hover uses parchment and forest text; selected controls use light forest and parchment text. Brass marks a pressed state, while a fine brass outline marks the selected terrain tile. The landscape remains available while changing tools.

### Landscape and Motion

Terrain, vegetation, water features, and wildlife use the original GLB asset pack in `assets/landscape/`. Plants, habitat props, and animal representations are projected from ecological snapshots; representative visuals do not create ecological populations or random simulation events. Authored animal clips loop for birds and pollinators (`Fly`), ducks (`Swim`), and beavers (`Walk`). Foliage sway, subtle pond movement, pollen over flowering hexes and mist over open water are presentation effects; pollen and mist stand still while the game is paused or motion is reduced. Pause stops presentation motion with simulation time; the reduced-motion preference quiets movement and reduces animation speed.

### Map Navigation and Selection

The camera is a perspective Camera3d view with an angled overview. Middle mouse drag orbits horizontally and tilts vertically; right mouse drag or Shift + middle mouse pans. WASD and arrow keys also pan; the wheel smoothly zooms, and Q/E rotate. Home restores the overview and End focuses the selected tile. Picking follows the visible raised terrain surface. Camera gestures are captured when they start over the landscape and never apply restoration tools. Toolbar and panel interactions remain separate.

## Do's and Don'ts

### Do:
- **Do** keep the established forest, parchment, brass, ink, leaf, and water colors recognizable.
- **Do** keep tools and overlays beside the landscape, and make selection visible with its brass outline.
- **Do** preserve the browser canvas focus outline and distinguish hover, pressed, selected, and paused states.
- **Do** keep terrain relief modest and let habitat assets and ecological overlays explain the landscape.
- **Do** derive plants and animal presence from ecological snapshots; keep visual animation outside ecological randomness and frame-dependent simulation ticks.
- **Do** honor the reduced-motion preference and pause state in landscape animation.
- **Do** use the embedded Alegreya font for the Bevy workbench.

### Don't:
- **Don't** present the new landscape as a flat map or as tall, separated hex pillars.
- **Don't** invent ecological populations or simulation events to populate the presentation.
- **Don't** treat the mockup's decorative woodland illustrations or leaf borders as required assets.
- **Don't** imply that Bevy embeds Federant; only Alegreya is embedded there.
- **Don't** describe the stylized-naturalistic asset pack as photorealistic or as a finished commercial release.
