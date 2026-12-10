#!/bin/sh
# Keep the host-coupled AppImage excludelist and graphics transports on the host.
case "$1" in
    libc.so*|libm.so*|libdl.so*|libpthread.so*|librt.so*|libresolv.so*|libutil.so*|ld-linux*|libanl.so*|libBrokenLocale.so*|libcidn.so*|libmvec.so*|libnss_*.so*|libthread_db.so*) exit 0 ;;
    libGL*.so*|libEGL*.so*|libOpenGL*.so*|libvulkan*.so*|libglapi.so*|libdrm*.so*|libgbm*.so*|libgallium*.so*|*_dri.so) exit 0 ;;
    libwayland-*.so*|libX11*.so*|libxcb.so*|libxcb-dri*.so*|libfontconfig.so*) exit 0 ;;
    libstdc++.so*|libgcc_s.so*|libasound.so*|libfreetype.so*|libharfbuzz.so*|libcom_err.so*|libexpat.so*|libgpg-error.so*|libICE.so*|libSM.so*|libusb-1.0.so*|libuuid.so*|libz.so*|libjack.so*|libpipewire-0.3.so*|libfribidi.so*|libgmp.so*) exit 0 ;;
esac
exit 1
