import type { Model } from './engine'

export function Mark() {
  return (
    <svg width="32" height="32" viewBox="0 0 36 36" aria-hidden>
      <path fill="#89efda" d="M1 28 15 4h7L8 28z" />
      <path fill="#59ceba" d="M12 28 23 9l3.5 6L19 28z" />
      <path fill="#38a595" d="m23 28 5.5-9.5L34 28z" />
    </svg>
  )
}

export function ModelMark({ model, size = 22 }: { model: Model; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="-12 -12 24 24" aria-hidden style={{ color: model.color }}>
      {model.id === 'claude' ? (
        Array.from({ length: 12 }, (_, i) => (
          <path
            key={i}
            fill="currentColor"
            transform={'rotate(' + i * 30 + ')'}
            d={'M-1 0 -1.4 -' + (i % 3 === 0 ? 9 : 11) + ' 1 -10 1.2 0Z'}
          />
        ))
      ) : model.id === 'gemini' ? (
        <path fill="currentColor" d="M0-12Q1-1 12 0Q1 1 0 12Q-1 1-12 0Q-1-1 0-12" />
      ) : (
        <g fill="none" stroke="currentColor" strokeWidth="1.65">
          {Array.from({ length: model.id === 'qwen' ? 3 : 6 }, (_, i) => (
            <path
              key={i}
              transform={'rotate(' + i * (model.id === 'qwen' ? 120 : 60) + ')'}
              d={
                model.id === 'qwen'
                  ? 'M0 -10 8 4H0L-4 -4Z'
                  : model.id === 'gpt'
                    ? 'M-4 2V-5A5.45 5.45 0 0 1 6.4 -7.1L7 -5.6'
                    : 'M0 -10Q12 -7 2 3Z'
              }
            />
          ))}
        </g>
      )}
    </svg>
  )
}

// Two views of the same project. Keep the diagrams legible at different pane widths.
export function Diagram({ kind }: { kind: string }) {
  const branches = kind === 'branches'
  return (
    <div className={'diagram ' + kind}>
      <svg
        role="img"
        aria-label={
          branches
            ? 'One main branch with two separate worktrees'
            : 'Two independent sandboxes on a shared read-only base'
        }
        viewBox="0 0 390 142"
      >
        {branches ? (
          <g>
            <g strokeWidth="1.8" fill="none">
              <path stroke="#74879e" d="M34 70H355" />
              <path stroke="#83ddc8" d="M78 70C114 70 100 28 142 28H292" />
              <path stroke="#9fa1fa" d="M133 70C168 70 155 112 194 112H292" />
              <path
                stroke="#72938e"
                strokeDasharray="4 4"
                d="M295 28Q318 28 335 70M295 112Q318 112 335 70"
              />
            </g>
            {[
              [70, '#9bacbf', [40, 78, 133, 232, 335]],
              [28, '#72debf', [142, 211, 286]],
              [112, '#a3a3ff', [194, 248, 286]],
            ].map(([y, color, xs]) => (
              <g key={String(y)}>
                {(xs as number[]).map((x) => (
                  <circle
                    key={x}
                    cy={Number(y)}
                    cx={x}
                    r="5"
                    stroke={String(color)}
                    strokeWidth="2"
                    fill="#1a222d"
                  />
                ))}
              </g>
            ))}
            <text x="29" y="55">
              main
            </text>
            <text x="36" y="31" fill="#83e4c9">
              Agent A
            </text>
            <text x="85" y="116" fill="#b5b1ff">
              Agent B
            </text>
            <text x="316" y="55">
              test
            </text>
          </g>
        ) : (
          <g>
            {[97, 293].map((x, i) => (
              <g
                key={x}
                transform={'translate(' + x + ' 48)'}
                stroke={i ? '#aaa6ff' : '#6adac5'}
                strokeLinejoin="round"
              >
                <path fill={i ? '#27263b' : '#172f30'} d="M-57-11 0-34 57-11V18L0 41-57 18Z" />
                <path fill={i ? '#343351' : '#224640'} d="M-57-11 0-34 57-11 0 12Z" />
                <path fill="none" d="M0 12V41M-57-2 0 21 57-2" opacity=".66" />
                <path strokeDasharray="3 3" d="M0 42V58" />
                <text stroke="none" x="0" y="-7" textAnchor="middle" fill={i ? '#cfcbff' : '#9af1e1'}>
                  Agent {i ? 'B' : 'A'}
                </text>
              </g>
            ))}
            <rect x="40" y="106" width="310" height="25" rx="5" fill="#1e2733" stroke="#475567" />
            <text x="195" y="122" textAnchor="middle">
              Read-only base image
            </text>
          </g>
        )}
      </svg>
    </div>
  )
}
