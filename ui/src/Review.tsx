import { useState } from 'react'
import messages from '../../examples/budget.a2ui.json'
import { reviewSurface } from './surface'

const review = reviewSurface(messages)
export function Review({ onAdd }: { onAdd: (items: string[]) => void }) {
  const [selected, setSelected] = useState(
    () => review?.choices.filter((c) => c.value).map((c) => c.id) ?? [],
  )
  if (!review) return <p>Unsupported review. The text response is still available.</p>
  return (
    <section className="review">
      <div className="row">
        <h2>{review.title}</h2>
        <div className="spacer" />
        <small>A2UI · Sample</small>
      </div>
      {review.choices.map((c) => (
        <label key={c.id}>
          <input
            type="checkbox"
            checked={selected.includes(c.id)}
            onChange={(e) =>
              setSelected(e.target.checked ? [...selected, c.id] : selected.filter((id) => id !== c.id))
            }
          />
          {c.label}
        </label>
      ))}
      <button
        className="use"
        disabled={!selected.length}
        onClick={() => onAdd(review.choices.filter((c) => selected.includes(c.id)).map((c) => c.label))}
      >
        Add tests to draft
      </button>
      <details className="packet">
        <summary>View UI description</summary>
        <pre>{JSON.stringify(messages, null, 2)}</pre>
      </details>
    </section>
  )
}
