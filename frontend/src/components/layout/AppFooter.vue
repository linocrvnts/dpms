<template>
  <footer class="footer footer-transparent d-print-none">
    <div class="container-xl">
      <div class="row text-center align-items-center flex-row-reverse">
        <div class="col-lg-auto ms-lg-auto">
          <ul class="list-inline list-inline-dots mb-0">
            <li class="list-inline-item">
              <a href="#" class="link-secondary">Support</a>
            </li>
            <li class="list-inline-item">
              <RouterLink to="/privacy-policy" class="link-secondary">Privacy Policy</RouterLink>
            </li>
            <li class="list-inline-item">
              <RouterLink to="/terms-of-service" class="link-secondary">Terms &amp; Conditions</RouterLink>
            </li>
          </ul>
        </div>
        <div class="col-12 col-lg-auto mt-3 mt-lg-0">
          <ul class="list-inline list-inline-dots mb-0">
            <li class="list-inline-item">
              Copyright &copy; {{ year }}
              <RouterLink to="/dashboard" class="link-secondary">{{ APP_NAME }}</RouterLink>.
              All rights reserved.
            </li>
          </ul>
        </div>
      </div>
    </div>
  </footer>
</template>

<script setup>
import { RouterLink } from 'vue-router'
const year = new Date().getFullYear()

import { APP_NAME } from '@/config/app'
</script>
