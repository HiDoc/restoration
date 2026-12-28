import { readFileSync, readdirSync } from 'node:fs'
import { basename, dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const folder = join(root, 'assets/landscape')
export const requiredModels = ['oak', 'birch', 'conifer', 'willow', 'shrub', 'grass', 'flowers', 'reeds', 'rocks', 'dead_tree', 'log', 'mushrooms', 'nest_box', 'pond', 'bird', 'duck', 'butterfly', 'bee', 'beaver']
const expectedClips = { bird: ['Fly', 2], butterfly: ['Fly', 2], bee: ['Fly', 2], beaver: ['Walk', 3], duck: ['Swim', 1] }

function assert(condition, message) {
  if (!condition) throw new Error(message)
}

export function inspectGlb(filename) {
  const bytes = readFileSync(filename)
  assert(bytes.length >= 20 && bytes.toString('ascii', 0, 4) === 'glTF', `${filename}: invalid GLB header`)
  assert(bytes.readUInt32LE(4) === 2 && bytes.readUInt32LE(8) === bytes.length, `${filename}: invalid version or declared length`)
  let cursor = 12
  let json
  let binary
  while (cursor < bytes.length) {
    assert(cursor + 8 <= bytes.length, `${filename}: truncated chunk header`)
    const length = bytes.readUInt32LE(cursor)
    const kind = bytes.readUInt32LE(cursor + 4)
    cursor += 8
    assert(length % 4 === 0 && cursor + length <= bytes.length, `${filename}: invalid chunk bounds`)
    const chunk = bytes.subarray(cursor, cursor + length)
    if (kind === 0x4e4f534a) json = JSON.parse(chunk.toString('utf8').trim())
    if (kind === 0x004e4942) binary = chunk
    cursor += length
  }
  assert(json?.asset?.version === '2.0' && binary, `${filename}: missing glTF JSON or embedded binary`)
  assert(json.scenes?.[0]?.nodes?.length && json.meshes?.length && json.materials?.length, `${filename}: no renderable scene, mesh, or material`)
  for (const buffer of json.buffers || []) assert(!buffer.uri, `${filename}: external buffers must be embedded`)
  for (const image of json.images || []) assert(!image.uri || image.uri.startsWith('data:'), `${filename}: external image ${image.uri} is not packaged`)
  let vertices = 0
  for (const mesh of json.meshes) {
    for (const primitive of mesh.primitives || []) {
      const positions = json.accessors?.[primitive.attributes?.POSITION]
      assert(positions?.count >= 3 && positions.type === 'VEC3', `${filename}: invalid geometry`)
      assert(primitive.attributes.NORMAL !== undefined, `${filename}: missing lighting normals`)
      assert(primitive.material !== undefined && json.materials[primitive.material], `${filename}: missing PBR material`)
      vertices += positions.count
    }
  }
  for (const view of json.bufferViews || []) {
    assert((view.byteOffset || 0) + view.byteLength <= binary.length, `${filename}: buffer view exceeds binary data`)
  }
  const clips = (json.animations || []).map(animation => {
    assert(animation.channels?.length, `${filename}: animation has no target channels`)
    let duration = 0
    for (const channel of animation.channels) {
      assert(json.nodes[channel.target.node], `${filename}: animation target does not exist`)
      const sampler = animation.samplers[channel.sampler]
      const times = json.accessors[sampler.input]
      const output = json.accessors[sampler.output]
      assert(times?.count >= 2 && times.type === 'SCALAR' && times.componentType === 5126, `${filename}: invalid animation time keys`)
      assert(output?.count >= times.count, `${filename}: missing animation output`)
      duration = Math.max(duration, (times.max?.[0] || 0) - (times.min?.[0] || 0))
      const view = json.bufferViews[output.bufferView]
      const stride = view.byteStride || ({ VEC3: 3, VEC4: 4, SCALAR: 1 }[output.type] * 4)
      const start = (view.byteOffset || 0) + (output.byteOffset || 0)
      const width = { VEC3: 3, VEC4: 4, SCALAR: 1 }[output.type]
      let changes = false
      for (let key = 1; key < output.count; key++) {
        for (let component = 0; component < width; component++) {
          if (Math.abs(binary.readFloatLE(start + key * stride + component * 4) - binary.readFloatLE(start + component * 4)) > 0.00001) changes = true
        }
      }
      assert(changes, `${filename}: animation channel is constant`)
    }
    assert(duration > 0, `${filename}: animation has no duration`)
    return { name: animation.name, channels: animation.channels.length, duration }
  })
  return { file: basename(filename), bytes: bytes.length, meshes: json.meshes.length, vertices, materials: json.materials.length, clips }
}

if (resolve(process.argv[1] || '') === fileURLToPath(import.meta.url)) {
  try {
    const files = new Set(readdirSync(folder))
    const results = requiredModels.map(name => {
      assert(files.has(`${name}.glb`), `Missing required model: ${name}.glb`)
      const asset = inspectGlb(join(folder, `${name}.glb`))
      if (expectedClips[name]) {
        const [clip, channels] = expectedClips[name]
        assert(asset.clips.length === 1 && asset.clips[0].name === clip && asset.clips[0].channels >= channels, `${name}: expected one complete ${clip} clip with at least ${channels} channels`)
      }
      return asset
    })
    console.log(JSON.stringify({ models: results.length, bytes: results.reduce((sum, asset) => sum + asset.bytes, 0), assets: results }, null, 2))
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error))
    process.exitCode = 1
  }
}
