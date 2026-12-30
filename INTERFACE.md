draft


PAM-backed login


main panel with a top bar with multiple views:
- cluster
- nodes
- users
- shares
- services
- secrets
- networking
- log out

# cluster panel

node-based overview of the cluster, each node lists its hostname, IP address, and whether or not it is up. it also has a content field.

on the left is a scrollable component list, a component is a block that can be dragged into the content field. connectors on the sides of these blocks allow users to configure multiple nodes with the same service in a cluster, nodes that are not connected act separately for that service. 

connections can also be made for firewall ports, next to a cluster connector, a component has connectors for its relevant ports, connecting from that connector to another node creates a firewall rule allowing that node access to that port. 

on the right is a toolbox, this allows the user to switch between pan, select, creating connections, etc. this may be expanded in the future as the control surface for the cluster panel grows

this panel primarily modifies firewall rules for nodes as well as imports and connection settings for services. 

# nodes panel

an overview of each node, a button to promote a node to a master, a button to generate a deploytarget.iso that can be used to auto-provision new nodes, and a way to open a detailed management panel for each node, which includes an interactive terminal, log view, performance status, currently running services, firewall status and reboot control, as well as a button to push an update to that node. each node has its own folder and set of nix files.

# users panel

this is where the user can create users for the cluster, a user becomes a component that can be added to nodes via the cluster panel. each user is its own nix file.

# shares panel

here the user can configure file shares, which location to share with what other nodes, they can also configure clustered file storage here. 


# services panel

here, the user can configure services. there's some specifics to how these will have to be configured so that they can be properly auto-configured by the cluster panel and such, but should be relatively free-flowing, preferably some kind of text editor with proper LSP support and nice creature-comforts (check the github.io site's patch editor)

# secrets panel

a place to configure integrated SOPS-nix, which needs to be fully automated. this will need some tinkering on how it is handled. 

this is also where a user can save their secrets. 

# networking panel

here, the user can configure overlay networking and VPNs, i'd like to do gerbil tunnels since they do not require NAT port forwarding and will allow the cluster to exist across multiple separate networks. 

# logout

this is a button that logs the user out. 

