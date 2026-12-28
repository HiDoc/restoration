# Original landscape assets

`assets/landscape/` contains original procedural models generated with Blender 5.2.1 by `scripts/generate-landscape-assets.py`. The generator uses a fixed seed and no downloaded models, textures, or other third-party assets. These generated assets are original project artwork and are covered by the repository MIT license.

All `.glb` models use glTF's Y-up coordinates, face +Z forward, and use a root at ground level. Vegetation and props are authored at the five-unit tile scale used by the Bevy world. Wildlife models are deliberately smaller than vegetation and may be scaled by the renderer for visibility. Materials are embedded PBR materials with roughness tuned for an outdoor, stylized-naturalistic look. Models use named child nodes for moving parts.

| File | Contents | Approximate size |
| --- | --- | ---: |
| `oak.glb` | Branched broadleaf oak with clustered canopy | 5.2 units tall |
| `birch.glb` | White-barked birch with branch structure and lenticels | 4.8 units tall |
| `conifer.glb` | Layered evergreen with radial boughs | 5.8 units tall |
| `willow.glb` | Broad willow crown with hanging leaf sprays | 4.4 units tall |
| `shrub.glb` | Multi-lobed native shrub | 0.7 units tall |
| `grass.glb` | Individual grass blades in a compact tuft | 0.5 units tall |
| `flowers.glb` | Grass tuft with small flowering stems and petals | 0.6 units tall |
| `reeds.glb` | Reed cluster with leaves and cattail heads | 1.3 units tall |
| `rocks.glb` | Three differently sized fieldstones | 0.5 units wide |
| `dead_tree.glb` | Standing broken snag with snapped branch tips | 3.7 units tall |
| `log.glb` | Fallen timber and cut end | 1.3 units long |
| `mushrooms.glb` | Clustered-speck cap mushroom | 0.3 units tall |
| `nest_box.glb` | Nest box with roof and entry opening | 0.7 units tall |
| `pond.glb` | Small still-water pool with a stone rim | 2 units wide |
| `bird.glb` | Robin-like small bird with head, bill, breast, tail and wings | 0.7 units long |
| `duck.glb` | Duck with neck, broad bill, wings and webbed feet | 0.8 units long |
| `beaver.glb` | Beaver with muzzle, incisors, paddle tail and four legs | 0.9 units long |
| `butterfly.glb` | Patterned butterfly with articulated wings | 0.6 units across |
| `bee.glb` | Banded bumblebee with articulated wings | 0.5 units across |

The animal files contain one native glTF animation apiece. The renderer should loop these clips:

| File | Clip | Animated channels |
| --- | --- | ---: |
| `bird.glb` | `Fly` | 2, left and right wing pivots |
| `butterfly.glb` | `Fly` | 2, left and right wing pivots |
| `bee.glb` | `Fly` | 2, left and right wing pivots |
| `duck.glb` | `Swim` | 1, body bob |
| `beaver.glb` | `Walk` | 3, body bob and alternating leg pivots |

`SOURCE_GENERATED.blend` contains the rendered habitat scene and an `Original GLB Source Models` collection with the source meshes. The review render is `.impeccable/mocks/landscape-preview.png`. Rebuild both the model pack and preview from the repository root with:

```sh
/opt/homebrew/bin/blender --background --factory-startup --gpu-backend metal --python scripts/generate-landscape-assets.py -- --output-root .
```
