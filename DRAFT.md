draft

a single flake and application that provides a master node for a cluster, which hosts a docker swarm master node and a webUI to configure the cluster (see INTERFACE.md).

the flake gains additional nodes as the user modifies it with the webUI, master nodes have docker swarm in master mode and are synced for webUI use (the flake is stored in replicated shared storage between master nodes automatically), while non-master nodes simply have the infrastructure services (such as VPNs and network shares) and the configured services. 

we already have a refrence webUI that modifies a flake (See nix-web-gui), though this is a significantly more complex application, and also gains management functionality as well as bulk updating. it needs to be possible to, after editing the configuration, push the update out to all nodes from a master node, with magic rollback and warnings/errors visible in the GUI. this is more similar to nix-connect. 

by default, i'd like for the cluster to auto-configure itself with a VPN overlay network. and to treat that as its primary network with master nodes being entry/exit nodes (hosting eg the reverse proxy and DNS.)

