import { css } from '@/styled-system/css'
import { grid } from '@/styled-system/patterns'

interface StatGridProps {
  items: Array<{ label: string; value: string }>
}

export const StatGrid = (props: StatGridProps) => (
  <dl className={grid({ columns: { base: 2, md: 3 }, gap: '4', my: '8' })}>
    {props.items.map(item => (
      <div
        key={item.label}
        className={css({ borderWidth: '1px', rounded: 'md', p: '4' })}
      >
        <dt className={css({ textStyle: 'sm', color: 'fg.muted' })}>
          {item.label}
        </dt>
        <dd
          className={css({
            mt: '1',
            textStyle: '3xl',
            fontWeight: 'bold',
            color: 'fg.headline'
          })}
        >
          {item.value}
        </dd>
      </div>
    ))}
  </dl>
)
