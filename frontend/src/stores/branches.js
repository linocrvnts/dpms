import { defineStore } from 'pinia'
import { ref } from 'vue'
import { gql } from '@/lib/gqlClient'

const BRANCHES_QUERY = `
  query Branches($activeOnly: Boolean) {
    branches(activeOnly: $activeOnly) {
      id name address phone email isActive createdAt updatedAt
    }
  }
`

const CREATE_BRANCH_MUTATION = `
  mutation CreateBranch($input: CreateBranchInput!) {
    createBranch(input: $input) {
      id name address phone email isActive createdAt updatedAt
    }
  }
`

const UPDATE_BRANCH_MUTATION = `
  mutation UpdateBranch($id: UUID!, $input: UpdateBranchInput!) {
    updateBranch(id: $id, input: $input) {
      id name address phone email isActive createdAt updatedAt
    }
  }
`

export const useBranchesStore = defineStore('branches', () => {
  const branches = ref([])
  const loading  = ref(false)

  async function fetchBranches(activeOnly = false) {
    loading.value = true
    try {
      const data = await gql(BRANCHES_QUERY, { activeOnly })
      branches.value = data.branches
    } finally {
      loading.value = false
    }
  }

  async function createBranch(input) {
    const data = await gql(CREATE_BRANCH_MUTATION, { input })
    branches.value.push(data.createBranch)
    return data.createBranch
  }

  async function updateBranch(id, input) {
    const data = await gql(UPDATE_BRANCH_MUTATION, { id, input })
    const idx = branches.value.findIndex(b => b.id === id)
    if (idx !== -1) branches.value[idx] = data.updateBranch
    return data.updateBranch
  }

  return { branches, loading, fetchBranches, createBranch, updateBranch }
})
