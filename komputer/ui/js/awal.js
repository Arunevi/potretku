// Dijalankan sebelum apa pun tergambar, supaya jendela gelap tidak berkedip putih.
document.documentElement.dataset.tema = matchMedia('(prefers-color-scheme: dark)').matches ? 'gelap' : 'terang'
