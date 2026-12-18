import type { Spec, StyleBlock, StyleEntryRef } from '@pandacss/compiler'
import { type Inspect, type RuleModuleLike, type SourceIndex, createSourceIndex, getSourceText } from './shared'

export const sortPropertiesRuleName = 'sort-properties'

export const defaultGroupOrder = [
  'System',
  'Container',
  'Display',
  'Visibility',
  'Position',
  'Transform',
  'Flex Layout',
  'Grid Layout',
  'Layout',
  'Border',
  'Border Radius',
  'Width',
  'Height',
  'Margin',
  'Padding',
  'Color',
  'Typography',
  'Background',
  'Background Gradient',
  'Shadow',
  'Table',
  'List',
  'Scroll',
  'Interactivity',
  'Transition',
  'Animation',
  'Effect',
  'Mask',
  'Focus Ring',
  'Other',
]

export interface SortPropertiesRuleOptions {
  inspect: Inspect
  spec: Pick<Spec, 'utilities' | 'propertyOrder'>
}

interface Member {
  name: string | undefined
  slot: [number, number]
  rank: number[] | undefined
  afterBlankLine: boolean
}

interface SortOptions {
  groupOrder?: string[]
  allowLineSeparatedGroups?: boolean
}

interface Plan {
  members: Member[]
  sorted: Member[]
  region: [number, number]
  moved: number
  fixable: boolean
}

const UTILITY_TIER = 1

const tierOf: Partial<Record<StyleEntryRef['kind'], number>> = {
  'pattern-prop': 0,
  'recipe-variant': 0,
  utility: UTILITY_TIER,
  unknown: 2,
  condition: 3,
  selector: 3,
}

export function createSortPropertiesRule(options: SortPropertiesRuleOptions): RuleModuleLike {
  const { utilities, propertyOrder } = options.spec
  const orderOf = new Map(propertyOrder.map((property, index) => [property, index]))

  return {
    meta: {
      type: 'layout',
      docs: {
        description: 'Sort style properties by group: layout, then box, typography, visuals, and conditions last.',
      },
      fixable: 'code',
      schema: [
        {
          type: 'object',
          properties: {
            groupOrder: { type: 'array', items: { type: 'string' }, uniqueItems: true },
            allowLineSeparatedGroups: { type: 'boolean' },
          },
          additionalProperties: false,
        },
      ],
      messages: {
        unsorted: 'Expected "{{expected}}" before "{{actual}}".',
      },
    },
    create(context) {
      const configured = context.options?.[0] as SortOptions | undefined
      const groupOrder = configured?.groupOrder ?? defaultGroupOrder
      const splitOnBlankLines = configured?.allowLineSeparatedGroups ?? true
      const groupIndex = new Map(groupOrder.map((group, index) => [group, index]))
      const otherGroup = groupIndex.get('Other') ?? groupOrder.length

      const propertyOf = (entry: StyleEntryRef) => entry.canonicalName ?? utilities.shorthands[entry.name] ?? entry.name

      const utilityRank = (entry: StyleEntryRef) => {
        const property = propertyOf(entry)
        const group = utilities.properties[property]?.group
        const index = group === undefined ? undefined : groupIndex.get(group)

        return [index ?? otherGroup, orderOf.get(property) ?? propertyOrder.length]
      }

      const rankOf = (entry: StyleEntryRef | undefined) => {
        if (!entry) return undefined
        if (propertyOf(entry) === 'all' && entry.kind !== 'condition') return [UTILITY_TIER, -1]

        const tier = tierOf[entry.kind]
        if (tier === undefined) return undefined

        return tier === UTILITY_TIER ? [tier, ...utilityRank(entry)] : [tier]
      }

      return {
        Program() {
          const inspection = options.inspect(context)
          const text = getSourceText(context)
          if (!inspection || !text) return

          const source = createSourceIndex(text)
          const entries = entriesByPath(inspection.styleEntries)

          const plans = inspection.styleBlocks
            .filter((block) => block.members.length > 0)
            .map((block) =>
              planBlock(block, source, splitOnBlankLines, (name) => rankOf(entries.get(entryKey(block, name)))),
            )

          const fixers = plans.filter((plan) => plan.moved !== -1 && plan.fixable)

          for (const plan of plans) {
            if (plan.moved === -1) continue

            const { members, sorted, moved, region } = plan
            const report: Parameters<typeof context.report>[0] = {
              messageId: 'unsorted',
              data: { expected: sorted[moved].name ?? '', actual: members[moved].name ?? '' },
              loc: {
                start: source.loc(members[moved].slot[0]),
                end: source.loc(members[moved].slot[1]),
              },
            }

            const fixedByAncestor = fixers.some((other) => other !== plan && contains(other.region, region))
            if (plan.fixable && !fixedByAncestor) {
              report.fix = (fixer) => fixer.replaceTextRange(region, renderBlock(plan, plans, text))
            }

            context.report(report)
          }
        },
      }
    },
  }
}

function entryKey(block: StyleBlock, name: string) {
  return [block.owner.kind, block.owner.index, ...block.path, name].join('\u0000')
}

function entriesByPath(entries: StyleEntryRef[]) {
  const byPath = new Map<string, StyleEntryRef>()

  for (const entry of entries) {
    const key = [entry.owner.kind, entry.owner.index, ...entry.path].join('\u0000')
    if (!byPath.has(key)) byPath.set(key, entry)
  }

  return byPath
}

function planBlock(
  block: StyleBlock,
  source: SourceIndex,
  splitOnBlankLines: boolean,
  rankOf: (name: string) => number[] | undefined,
): Plan {
  const members = blockMembers(block, source, rankOf)
  const sorted = sortSegments(members, splitOnBlankLines)
  const fixable = !hasTrailingComment(block, members, source)

  return {
    members,
    sorted,
    region: [members[0].slot[0], members[members.length - 1].slot[1]],
    moved: members.findIndex((member, index) => member !== sorted[index]),
    fixable,
  }
}

function blockMembers(
  block: StyleBlock,
  source: SourceIndex,
  rankOf: (name: string) => number[] | undefined,
): Member[] {
  let previousEnd = source.index(block.inner.start)

  const members = block.members.map((member, index) => {
    const start = source.index(member.span.start)
    const end = source.index(member.span.end)
    const leading =
      index === 0 ? firstComment(source.text, previousEnd, start) : ownLineComment(source.text, previousEnd, start)

    const gap = source.text.slice(previousEnd, start)
    previousEnd = end

    return {
      name: member.name,
      slot: [leading ?? start, end] as [number, number],
      rank: member.name === undefined ? undefined : rankOf(member.name),
      afterBlankLine: index > 0 && BLANK_LINE.test(gap),
    }
  })

  return members
}

const BLANK_LINE = /\n[ \t]*\r?\n/

/** Members only move among movable slots, never past a spread or computed key, and optionally never past a blank line. */
function sortSegments(members: Member[], splitOnBlankLines: boolean): Member[] {
  const sorted = [...members]
  let segment: number[] = []

  const flush = () => {
    const slots = segment.filter((slot) => members[slot].rank !== undefined)
    const ordered = slots.map((slot) => members[slot]).sort((a, b) => compareRanks(a.rank!, b.rank!))
    slots.forEach((slot, order) => (sorted[slot] = ordered[order]))
    segment = []
  }

  members.forEach((member, index) => {
    if (member.name === undefined) return flush()
    if (splitOnBlankLines && member.afterBlankLine) flush()
    segment.push(index)
  })

  flush()
  return sorted
}

function compareRanks(a: number[], b: number[]) {
  for (let index = 0; index < Math.max(a.length, b.length); index++) {
    const difference = (a[index] ?? 0) - (b[index] ?? 0)
    if (difference !== 0) return difference
  }

  return 0
}

/** The block's text in sorted order, with every block nested inside it sorted too. */
function renderBlock(plan: Plan, plans: Plan[], text: string): string {
  const { members } = plan
  const sorted = plan.fixable ? plan.sorted : members
  let output = ''

  members.forEach((member, index) => {
    if (index > 0) output += text.slice(members[index - 1].slot[1], member.slot[0])
    output += renderRange(sorted[index].slot, plans, text, plan)
  })

  return output
}

function renderRange([start, end]: [number, number], plans: Plan[], text: string, parent: Plan): string {
  const inside = plans.filter((plan) => plan !== parent && contains([start, end], plan.region))
  const outermost = inside
    .filter((plan) => !inside.some((other) => other !== plan && contains(other.region, plan.region)))
    .sort((a, b) => a.region[0] - b.region[0])

  let output = ''
  let cursor = start

  for (const plan of outermost) {
    output += text.slice(cursor, plan.region[0]) + renderBlock(plan, plans, text)
    cursor = plan.region[1]
  }

  return output + text.slice(cursor, end)
}

function contains(outer: [number, number], inner: [number, number]) {
  return outer[0] <= inner[0] && inner[1] <= outer[1]
}

/** A comment on the same line as the member before it would end up after a different member. */
function hasTrailingComment(block: StyleBlock, members: Member[], source: SourceIndex) {
  const ends = [...members.slice(1).map((member) => member.slot[0]), source.index(block.inner.end)]

  return members.some((member, index) => {
    const gap = source.text.slice(member.slot[1], ends[index])
    const comment = gap.search(/\/[/*]/)
    return comment !== -1 && !gap.slice(0, comment).includes('\n')
  })
}

function firstComment(text: string, from: number, to: number) {
  const comment = text.slice(from, to).search(/\/[/*]/)
  return comment === -1 ? undefined : from + comment
}

function ownLineComment(text: string, from: number, to: number) {
  const gap = text.slice(from, to)
  const lineBreak = gap.indexOf('\n')
  if (lineBreak === -1) return undefined

  const comment = gap.slice(lineBreak).search(/\/[/*]/)
  return comment === -1 ? undefined : from + lineBreak + comment
}
