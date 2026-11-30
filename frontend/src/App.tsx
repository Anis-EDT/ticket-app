import { createBrowserRouter, RouterProvider } from 'react-router'
import { Layout } from './components/Layout'
import { Empty } from './components/QueryStates'
import { DashboardPage } from './pages/DashboardPage'
import { TeamPage } from './pages/TeamPage'
import { TicketDetailPage } from './pages/TicketDetailPage'
import { TicketFormPage } from './pages/TicketFormPage'
import { TicketsPage } from './pages/TicketsPage'

const router = createBrowserRouter([
  {
    path: '/',
    element: <Layout />,
    children: [
      { index: true, element: <DashboardPage /> },
      { path: 'tickets', element: <TicketsPage /> },
      { path: 'tickets/nouveau', element: <TicketFormPage /> },
      { path: 'tickets/:id', element: <TicketDetailPage /> },
      { path: 'tickets/:id/modifier', element: <TicketFormPage /> },
      { path: 'equipe', element: <TeamPage /> },
      { path: '*', element: <Empty>Page introuvable.</Empty> },
    ],
  },
])

export default function App() {
  return <RouterProvider router={router} />
}
