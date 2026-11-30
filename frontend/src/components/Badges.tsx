import type { Priority, Service, Status } from '../api/types'
import { PRIORITY_LABEL, STATUS_LABEL } from '../labels'

export function StatusBadge({ status }: { status: Status }) {
  return <span className={`badge status-${status}`}>{STATUS_LABEL[status]}</span>
}

export function PriorityBadge({ priority }: { priority: Priority }) {
  return (
    <span className={`badge priority-${priority}`}>
      <span className="dot" aria-hidden />
      {PRIORITY_LABEL[priority]}
    </span>
  )
}

export function ServiceTag({ service }: { service: Service }) {
  return <span className="tag">{service}</span>
}
