#!/bin/bash
# module-setup.sh for NetworkManger TUI configuration
# see https://www.man7.org/linux/man-pages/man7/dracut.modules.7.html

# called by dracut
check() {
  # always include this dracut module in the initramfs
  return 0
}

# called by dracut
depends() {
  # it needs NetworkManager (nmcli, nmtui, D-Bus API), it does not work with other network handlers
  echo network-manager
  return 0
}

installkernel() {
  return 0
}

# install hook for dracut
install() {
  # fail if any install command fails (cannot be used globally as this file is sourced by dracut)
  set -e
  # install the hook for processing the boot parameters and enabling network support in dracut
  inst_hook cmdline 99 "$moddir/initrd-nmtui-cmdline.sh"

  # install the systemd service and the self-update script to the initramfs
  inst_multiple /etc/systemd/system/initrd-nmtui.service initrd-network-setup.sh dialog nmtui nmcli kill tput clear
  # the dialog to configure the network, see agama-netsetup
  inst_multiple -o agama-netsetup
  # the tools to activate the network devices on s390 (the znet module only needs chzdev)
  inst_multiple -o lszdev chzdev ping curl

  # enable the self-update service in the initramfs
  $SYSTEMCTL -q --root "$initdir" enable initrd-nmtui.service
  set +e
}
