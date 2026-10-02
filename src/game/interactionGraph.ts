/** The Codex's link graph: animals grouped by kind, each plant set beside the animals that feed on it. */
const GROUPS: ReadonlyArray<readonly [kind: string, heading: string]> = [
  ['bee', 'Bees'], ['hoverfly', 'Hoverflies'], ['butterfly', 'Butterflies'], ['moth', 'Moths'],
  ['bird', 'Birds'], ['mammal', 'Mammals'], ['fungus', 'Fungi'],
]

export interface GraphNode { id: string; y: number }
export interface GraphLayout { animals: GraphNode[]; plants: GraphNode[]; headings: Array<{ label: string; y: number }>; height: number }

export function layoutGraph(links: Array<{ animal: string; plant: string }>, info: (id: string) => { name: string; kind: string }, row: number): GraphLayout {
  const rank = (id: string) => {
    const i = GROUPS.findIndex(([kind]) => kind === info(id).kind)
    return i < 0 ? GROUPS.length : i
  }
  const animalIds = [...new Set(links.map(l => l.animal))].sort((a, b) => rank(a) - rank(b) || info(a).name.localeCompare(info(b).name))
  const headings: GraphLayout['headings'] = []
  const animals: GraphNode[] = []
  let y = 0
  for (const id of animalIds) {
    const label = GROUPS[rank(id)]?.[1] ?? 'Others'
    if (headings[headings.length - 1]?.label !== label) {
      headings.push({ label, y })
      y += row
    }
    animals.push({ id, y })
    y += row
  }

  // Each plant goes at the mean height of its animals, pushed down only as far as it must to clear the one above:
  // lines stay short and rarely cross.
  const animalY = new Map(animals.map(node => [node.id, node.y]))
  const mean = new Map<string, number[]>()
  for (const link of links) mean.set(link.plant, [...(mean.get(link.plant) ?? []), animalY.get(link.animal)!])
  const wanted = [...mean].map(([id, ys]) => ({ id, y: ys.reduce((a, b) => a + b, 0) / ys.length })).sort((a, b) => a.y - b.y)
  const plants: GraphNode[] = []
  let last = -row
  for (const { id, y: at } of wanted) {
    last = Math.max(at, last + row)
    plants.push({ id, y: last })
  }

  return { animals, plants, headings, height: Math.max(y, last + row) }
}
