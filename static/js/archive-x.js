/* ARCHIVE X — Vanilla JS interaction helpers (no external libraries) */
(() => {
  'use strict';

  // 1. Delete confirmation modal on Case Dossier
  const deleteTrigger = document.querySelector('[data-open-delete-modal]');
  const deleteDialog = document.getElementById('ax-delete-dialog');
  const cancelDeleteBtn = document.querySelector('[data-close-delete-modal]');

  if (deleteTrigger && deleteDialog) {
    deleteTrigger.addEventListener('click', () => {
      if (typeof deleteDialog.showModal === 'function') {
        deleteDialog.showModal();
      } else {
        deleteDialog.setAttribute('open', 'true');
      }
    });
  }

  if (cancelDeleteBtn && deleteDialog) {
    cancelDeleteBtn.addEventListener('click', () => {
      if (typeof deleteDialog.close === 'function') {
        deleteDialog.close();
      } else {
        deleteDialog.removeAttribute('open');
      }
    });
  }

  // 2. Unsaved changes protection on New / Edit Case form
  const guardedForm = document.querySelector('form[data-dirty-guard="true"]');
  if (guardedForm) {
    let isDirty = false;
    let isSubmitting = false;

    const markDirty = () => {
      isDirty = true;
    };

    guardedForm.addEventListener('input', markDirty);
    guardedForm.addEventListener('change', markDirty);
    guardedForm.addEventListener('submit', () => {
      isSubmitting = true;
      isDirty = false;
    });

    window.addEventListener('beforeunload', (event) => {
      if (isDirty && !isSubmitting) {
        event.preventDefault();
        event.returnValue = '';
      }
    });

    const cancelLink = document.querySelector('[data-cancel-guard="true"]');
    if (cancelLink) {
      cancelLink.addEventListener('click', (event) => {
        if (isDirty && !isSubmitting) {
          const confirmed = window.confirm(
            'You have unsaved changes in this dossier. Discard edits and leave this terminal?'
          );
          if (!confirmed) {
            event.preventDefault();
          } else {
            isDirty = false;
          }
        }
      });
    }
  }
})();
